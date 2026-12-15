use std::collections::VecDeque;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex as StdMutex};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter, Manager};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, ShortcutState};
use tokio::sync::{oneshot, Mutex, RwLock};
use tokio_util::sync::CancellationToken;

use crate::capture::{capture_primary_screen, primary_monitor_bounds, FrameDeduplicator};
use crate::coords::MonitorBounds;
use crate::input::{execute_batch, BatchEvent, BatchOutcome, EnigoInputDriver};
use crate::providers::{build_system_prompt, ConversationTurn, LlmClient};
use crate::safety::evaluate_safety;
use crate::schema::{parse_agent_response, AgentAction, Annotation};
use crate::settings::{save_settings, AgentMode, AppSettings};
use crate::ui_tree::read_active_ui_tree;
use crate::ws_bridge::WsBridge;

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum AgentStatus {
    Idle,
    Capturing,
    Thinking,
    AwaitingConfirmation,
    Executing,
    Error,
}

#[derive(Debug, Clone, Serialize)]
pub struct StatusEvent {
    pub status: AgentStatus,
    pub step: usize,
    pub detail: String,
    pub active: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct AgentMessageEvent {
    pub role: String,
    pub text: String,
    pub source: String,
    pub steered: bool,
    pub thought: Option<String>,
    pub actions_summary: Vec<String>,
    pub timestamp_ms: u64,
}

#[derive(Debug, Clone, Serialize)]
pub struct TelemetryEvent {
    pub capture_ms: u64,
    pub ui_tree_ms: u64,
    pub llm_ms: u64,
    pub ui_elements: usize,
    pub frame_changed: bool,
    pub diff_score: f32,
    pub window_title: String,
    pub permission_warning: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct OverlayRenderEvent {
    pub annotations: Vec<Annotation>,
    pub overlay_text: String,
    pub mode: AgentMode,
    pub active: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct ConfirmationRequestEvent {
    pub id: u64,
    pub reasons: Vec<String>,
    pub matched_keywords: Vec<String>,
    pub actions: Vec<AgentAction>,
    pub overlay_text: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct CursorMoveEvent {
    pub x: u16,
    pub y: u16,
}

#[derive(Debug, Clone, Serialize)]
pub struct CursorClickEvent {
    pub x: u16,
    pub y: u16,
    pub button: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct AgentSnapshot {
    pub status: AgentStatus,
    pub active: bool,
    pub step: usize,
}

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

/// Coordinates mid-flight steering, step cancellation, confirmation gates, and emergency stops.
pub struct SteeringCoordinator {
    run_id: AtomicU64,
    active: AtomicBool,
    abort_all: AtomicBool,
    pub batch_cancel: Arc<AtomicBool>,
    step_cancel: StdMutex<CancellationToken>,
    steering_queue: StdMutex<VecDeque<String>>,
    pending_confirmation: Mutex<Option<(u64, oneshot::Sender<bool>)>>,
    confirm_seq: AtomicU64,
}

impl Default for SteeringCoordinator {
    fn default() -> Self {
        Self::new()
    }
}

impl SteeringCoordinator {
    pub fn new() -> Self {
        Self {
            run_id: AtomicU64::new(0),
            active: AtomicBool::new(false),
            abort_all: AtomicBool::new(false),
            batch_cancel: Arc::new(AtomicBool::new(false)),
            step_cancel: StdMutex::new(CancellationToken::new()),
            steering_queue: StdMutex::new(VecDeque::new()),
            pending_confirmation: Mutex::new(None),
            confirm_seq: AtomicU64::new(1),
        }
    }

    pub fn is_active(&self) -> bool {
        self.active.load(Ordering::SeqCst)
    }

    pub fn is_aborted(&self) -> bool {
        self.abort_all.load(Ordering::SeqCst)
    }

    pub fn current_run_id(&self) -> u64 {
        self.run_id.load(Ordering::SeqCst)
    }

    pub fn start_run(&self) -> u64 {
        let id = self.run_id.fetch_add(1, Ordering::SeqCst) + 1;
        self.abort_all.store(false, Ordering::SeqCst);
        self.batch_cancel.store(false, Ordering::SeqCst);
        self.active.store(true, Ordering::SeqCst);
        {
            let mut queue = self.steering_queue.lock().unwrap();
            queue.clear();
        }
        {
            let mut tok = self.step_cancel.lock().unwrap();
            *tok = CancellationToken::new();
        }
        id
    }

    pub fn finish_run(&self, run_id: u64) {
        if self.run_id.load(Ordering::SeqCst) == run_id {
            self.active.store(false, Ordering::SeqCst);
            self.batch_cancel.store(false, Ordering::SeqCst);
        }
    }

    pub fn current_step_token(&self) -> CancellationToken {
        self.step_cancel.lock().unwrap().clone()
    }

    pub fn reset_step_token(&self) -> CancellationToken {
        self.batch_cancel.store(false, Ordering::SeqCst);
        let fresh = CancellationToken::new();
        let mut guard = self.step_cancel.lock().unwrap();
        *guard = fresh.clone();
        fresh
    }

    /// Cancels the in-flight step immediately and queues a new user steering prompt.
    pub async fn steer(&self, new_prompt: String) {
        {
            let mut queue = self.steering_queue.lock().unwrap();
            queue.push_back(new_prompt);
        }
        self.batch_cancel.store(true, Ordering::SeqCst);
        {
            let mut guard = self.step_cancel.lock().unwrap();
            guard.cancel();
            *guard = CancellationToken::new();
        }
        if let Some((_, tx)) = self.pending_confirmation.lock().await.take() {
            let _ = tx.send(false);
        }
    }

    pub fn pop_steering(&self) -> Option<String> {
        let mut queue = self.steering_queue.lock().unwrap();
        queue.pop_front()
    }

    pub fn has_pending_steering(&self) -> bool {
        !self.steering_queue.lock().unwrap().is_empty()
    }

    /// Aborts the entire active agent loop, clears queued steering, and cancels any running batch.
    pub async fn emergency_stop(&self) {
        self.abort_all.store(true, Ordering::SeqCst);
        self.active.store(false, Ordering::SeqCst);
        self.batch_cancel.store(true, Ordering::SeqCst);
        {
            let mut queue = self.steering_queue.lock().unwrap();
            queue.clear();
        }
        {
            let guard = self.step_cancel.lock().unwrap();
            guard.cancel();
        }
        if let Some((_, tx)) = self.pending_confirmation.lock().await.take() {
            let _ = tx.send(false);
        }
    }

    pub async fn register_confirmation(&self) -> (u64, oneshot::Receiver<bool>) {
        let id = self.confirm_seq.fetch_add(1, Ordering::SeqCst);
        let (tx, rx) = oneshot::channel();
        let mut guard = self.pending_confirmation.lock().await;
        if let Some((_, prev_tx)) = guard.take() {
            let _ = prev_tx.send(false);
        }
        *guard = Some((id, tx));
        (id, rx)
    }

    pub async fn resolve_confirmation(&self, id: u64, approved: bool) -> bool {
        let mut guard = self.pending_confirmation.lock().await;
        if let Some((pending_id, _)) = guard.as_ref() {
            if *pending_id == id || id == 0 {
                if let Some((_, tx)) = guard.take() {
                    let _ = tx.send(approved);
                    return true;
                }
            }
        }
        false
    }
}

pub struct AgentRuntime {
    pub coordinator: Arc<SteeringCoordinator>,
    pub settings: Arc<RwLock<AppSettings>>,
    pub settings_path: PathBuf,
    pub ws_bridge: Arc<WsBridge>,
    pub executing_input: Arc<AtomicBool>,
    pub last_esc_ms: Arc<AtomicU64>,
    history: Mutex<Vec<ConversationTurn>>,
    dedup: Arc<StdMutex<FrameDeduplicator>>,
    llm: LlmClient,
    status: StdMutex<AgentSnapshot>,
}

impl AgentRuntime {
    pub fn new(
        settings: Arc<RwLock<AppSettings>>,
        settings_path: PathBuf,
        ws_bridge: Arc<WsBridge>,
        executing_input: Arc<AtomicBool>,
        last_esc_ms: Arc<AtomicU64>,
    ) -> Self {
        Self {
            coordinator: Arc::new(SteeringCoordinator::new()),
            settings,
            settings_path,
            ws_bridge,
            executing_input,
            last_esc_ms,
            history: Mutex::new(Vec::new()),
            dedup: Arc::new(StdMutex::new(FrameDeduplicator::new())),
            llm: LlmClient::new(),
            status: StdMutex::new(AgentSnapshot {
                status: AgentStatus::Idle,
                active: false,
                step: 0,
            }),
        }
    }

    pub fn snapshot(&self) -> AgentSnapshot {
        self.status.lock().unwrap().clone()
    }

    pub fn llm_client(&self) -> &LlmClient {
        &self.llm
    }

    pub async fn clear_history(&self) {
        self.history.lock().await.clear();
        self.dedup.lock().unwrap().invalidate();
    }

    fn set_status(&self, app: &AppHandle, status: AgentStatus, step: usize, detail: impl Into<String>) {
        let active = !matches!(status, AgentStatus::Idle | AgentStatus::Error);
        {
            let mut guard = self.status.lock().unwrap();
            guard.status = status;
            guard.step = step;
            guard.active = active;
        }
        let _ = app.emit(
            "agent:status",
            StatusEvent {
                status,
                step,
                detail: detail.into(),
                active,
            },
        );
    }

    pub async fn submit_or_steer(
        self: &Arc<Self>,
        app: AppHandle,
        prompt: String,
        source: String,
    ) -> Result<bool, String> {
        let trimmed = prompt.trim().to_string();
        if trimmed.is_empty() {
            return Err("Prompt cannot be empty".to_string());
        }

        if self.coordinator.is_active() {
            let _ = app.emit(
                "agent:message",
                AgentMessageEvent {
                    role: "user".to_string(),
                    text: trimmed.clone(),
                    source: source.clone(),
                    steered: true,
                    thought: None,
                    actions_summary: vec![],
                    timestamp_ms: now_ms(),
                },
            );
            let _ = app.emit("agent:steered", serde_json::json!({ "prompt": trimmed }));
            self.coordinator.steer(trimmed).await;
            return Ok(true); // steered existing run
        }

        let run_id = self.coordinator.start_run();
        let _ = app.emit(
            "agent:message",
            AgentMessageEvent {
                role: "user".to_string(),
                text: trimmed.clone(),
                source: source.clone(),
                steered: false,
                thought: None,
                actions_summary: vec![],
                timestamp_ms: now_ms(),
            },
        );

        {
            let mut hist = self.history.lock().await;
            hist.push(ConversationTurn {
                role: "user".to_string(),
                content: trimmed.clone(),
            });
            if hist.len() > 24 {
                let overflow = hist.len() - 24;
                hist.drain(0..overflow);
            }
        }

        let runtime = Arc::clone(self);
        tokio::spawn(async move {
            runtime.run_loop(app, run_id, trimmed).await;
        });

        Ok(false) // started new run
    }

    pub async fn emergency_stop(&self, app: &AppHandle, reason: &str) {
        self.coordinator.emergency_stop().await;
        self.executing_input.store(false, Ordering::SeqCst);
        let _ = app.global_shortcut().unregister("Escape");
        let _ = app.emit("overlay:clear", ());
        let _ = app.emit("agent:stopped", serde_json::json!({ "reason": reason }));
        self.set_status(app, AgentStatus::Idle, 0, reason);
    }

    async fn run_loop(self: Arc<Self>, app: AppHandle, run_id: u64, initial_goal: String) {
        // Dynamically register global Escape double-press listener only during active loops.
        let esc_runtime = Arc::clone(&self);
        let esc_app = app.clone();
        let _ = app.global_shortcut().on_shortcut("Escape", move |_app, _sc, ev| {
            if ev.state == ShortcutState::Pressed {
                let now = now_ms();
                let prev = esc_runtime.last_esc_ms.swap(now, Ordering::SeqCst);
                if prev > 0 && now.saturating_sub(prev) <= 500 {
                    let rt = Arc::clone(&esc_runtime);
                    let app_clone = esc_app.clone();
                    tauri::async_runtime::spawn(async move {
                        rt.emergency_stop(&app_clone, "Double-Esc emergency stop")
                            .await;
                    });
                }
            }
        });

        let mut active_goal = initial_goal;
        let max_steps = {
            let s = self.settings.read().await;
            s.max_steps.clamp(1, 50)
        };

        for step in 1..=max_steps {
            if self.coordinator.is_aborted() || self.coordinator.current_run_id() != run_id {
                break;
            }

            if let Some(new_steer) = self.coordinator.pop_steering() {
                active_goal = new_steer.clone();
                let mut hist = self.history.lock().await;
                hist.push(ConversationTurn {
                    role: "user".to_string(),
                    content: format!("[MID-FLIGHT STEERING — NEW DIRECTION]: {new_steer}"),
                });
            }

            let step_token = self.coordinator.reset_step_token();

            // 1. Capture screen + structural UI tree
            self.set_status(&app, AgentStatus::Capturing, step, "Capturing screen & UI tree");
            let current_settings = self.settings.read().await.clone();
            let dedup_arc = Arc::clone(&self.dedup);
            let format = current_settings.capture_format;

            let perception = tokio::task::spawn_blocking(move || {
                let mut dedup = dedup_arc.lock().unwrap();
                let frame = capture_primary_screen(&mut dedup, format)?;
                let ui_tree = read_active_ui_tree(&frame.monitor);
                Ok::<_, crate::capture::CaptureError>((frame, ui_tree))
            })
            .await;

            let (frame, ui_tree) = match perception {
                Ok(Ok(pair)) => pair,
                Ok(Err(err)) => {
                    let msg = format!("Screen capture failed: {err}");
                    let _ = app.emit(
                        "agent:message",
                        AgentMessageEvent {
                            role: "error".to_string(),
                            text: msg.clone(),
                            source: "system".to_string(),
                            steered: false,
                            thought: None,
                            actions_summary: vec![],
                            timestamp_ms: now_ms(),
                        },
                    );
                    self.set_status(&app, AgentStatus::Error, step, msg);
                    break;
                }
                Err(join_err) => {
                    self.set_status(&app, AgentStatus::Error, step, join_err.to_string());
                    break;
                }
            };

            if self.coordinator.is_aborted() {
                break;
            }
            if step_token.is_cancelled() || self.coordinator.has_pending_steering() {
                continue;
            }

            // Build prompt + history snapshot
            let bridge_dom = self.ws_bridge.format_dom_for_llm().await;
            let mut observation = format!(
                "Step {step}/{max_steps}. Active user goal: \"{active_goal}\"\nScreen: {}x{} (frame changed: {})\n{}",
                frame.width,
                frame.height,
                frame.changed,
                ui_tree.format_for_llm()
            );
            if let Some(dom) = bridge_dom {
                observation.push_str("\n\n");
                observation.push_str(&dom);
            }

            let system_prompt = build_system_prompt(
                current_settings.mode,
                &current_settings.overlay_style,
                &ui_tree.platform,
                &current_settings.language,
            );
            let history_snapshot = {
                let hist = self.history.lock().await;
                let len = hist.len();
                let start = len.saturating_sub(10);
                hist[start..].to_vec()
            };

            // 2. Call vision LLM (cancellable via mid-flight steering or emergency stop!)
            self.set_status(
                &app,
                AgentStatus::Thinking,
                step,
                format!("Thinking ({})", current_settings.active_model()),
            );

            let llm_start = Instant::now();
            let llm_future = self.llm.call_vision_model(
                &current_settings,
                &system_prompt,
                &history_snapshot,
                &frame.base64_data,
                &frame.mime_type,
                &observation,
            );

            let raw_result = tokio::select! {
                _ = step_token.cancelled() => {
                    if self.coordinator.is_aborted() {
                        break;
                    }
                    continue;
                }
                res = llm_future => res,
            };
            let llm_ms = llm_start.elapsed().as_millis() as u64;

            let _ = app.emit(
                "agent:telemetry",
                TelemetryEvent {
                    capture_ms: frame.capture_ms,
                    ui_tree_ms: ui_tree.capture_ms,
                    llm_ms,
                    ui_elements: ui_tree.elements.len(),
                    frame_changed: frame.changed,
                    diff_score: frame.diff_score,
                    window_title: ui_tree.window_title.clone(),
                    permission_warning: ui_tree.permission_warning.clone(),
                },
            );

            let raw_text = match raw_result {
                Ok(t) => t,
                Err(err) => {
                    let msg = err.to_string();
                    let _ = app.emit(
                        "agent:message",
                        AgentMessageEvent {
                            role: "error".to_string(),
                            text: msg.clone(),
                            source: "provider".to_string(),
                            steered: false,
                            thought: None,
                            actions_summary: vec![],
                            timestamp_ms: now_ms(),
                        },
                    );
                    self.set_status(&app, AgentStatus::Error, step, msg);
                    break;
                }
            };

            let mut parsed = match parse_agent_response(&raw_text) {
                Ok(p) => p,
                Err(err) => {
                    let msg = format!("Model response parse error: {err}");
                    let _ = app.emit(
                        "agent:message",
                        AgentMessageEvent {
                            role: "error".to_string(),
                            text: msg.clone(),
                            source: "parser".to_string(),
                            steered: false,
                            thought: None,
                            actions_summary: vec![],
                            timestamp_ms: now_ms(),
                        },
                    );
                    self.set_status(&app, AgentStatus::Error, step, msg);
                    break;
                }
            };

            // Apply and persist any overlay style changes requested by the model
            let mut style_changed = false;
            if let Some(patch) = &parsed.overlay_style {
                let mut s = self.settings.write().await;
                s.overlay_style.merge(patch);
                let _ = save_settings(&self.settings_path, &s);
                let _ = app.emit("overlay:style-updated", s.overlay_style.clone());
                style_changed = true;
            }
            for act in &parsed.actions {
                if let AgentAction::SetOverlayStyle { style } = act {
                    let mut s = self.settings.write().await;
                    s.overlay_style.merge(style);
                    let _ = save_settings(&self.settings_path, &s);
                    let _ = app.emit("overlay:style-updated", s.overlay_style.clone());
                    style_changed = true;
                }
            }

            // Hard Guide Mode guard: never allow OS mouse/keyboard actions in Guide Mode
            let mode_now = self.settings.read().await.mode;
            if mode_now == AgentMode::Guide {
                parsed.actions.retain(|a| !a.is_os_input());
            }

            // Render overlay annotations and subtitle card
            let _ = app.emit(
                "overlay:render",
                OverlayRenderEvent {
                    annotations: parsed.annotations.clone(),
                    overlay_text: parsed.overlay_text.clone(),
                    mode: mode_now,
                    active: true,
                },
            );

            let actions_summary: Vec<String> = parsed
                .actions
                .iter()
                .map(|a| a.action_type_name().to_string())
                .collect();

            {
                let mut hist = self.history.lock().await;
                hist.push(ConversationTurn {
                    role: "assistant".to_string(),
                    content: serde_json::to_string(&parsed).unwrap_or_else(|_| raw_text.clone()),
                });
            }

            let _ = app.emit(
                "agent:message",
                AgentMessageEvent {
                    role: "assistant".to_string(),
                    text: if parsed.overlay_text.is_empty() {
                        parsed.thought.clone()
                    } else {
                        parsed.overlay_text.clone()
                    },
                    source: "assistant".to_string(),
                    steered: false,
                    thought: if parsed.thought.is_empty() {
                        None
                    } else {
                        Some(parsed.thought.clone())
                    },
                    actions_summary: actions_summary.clone(),
                    timestamp_ms: now_ms(),
                },
            );

            // 3. Safety evaluation lock
            let safety = evaluate_safety(&parsed, &ui_tree.elements);
            if safety.blocked {
                self.set_status(
                    &app,
                    AgentStatus::AwaitingConfirmation,
                    step,
                    safety.reasons.join("; "),
                );
                let (conf_id, rx) = self.coordinator.register_confirmation().await;
                let _ = app.emit(
                    "agent:confirmation-required",
                    ConfirmationRequestEvent {
                        id: conf_id,
                        reasons: safety.reasons.clone(),
                        matched_keywords: safety.matched_keywords.clone(),
                        actions: parsed.actions.clone(),
                        overlay_text: parsed.overlay_text.clone(),
                    },
                );

                let approved = tokio::select! {
                    _ = step_token.cancelled() => false,
                    res = rx => res.unwrap_or(false),
                };

                if self.coordinator.is_aborted() {
                    break;
                }
                if self.coordinator.has_pending_steering() {
                    continue;
                }
                if !approved {
                    let _ = app.emit(
                        "agent:message",
                        AgentMessageEvent {
                            role: "system".to_string(),
                            text: "Sensitive action cancelled by user.".to_string(),
                            source: "safety".to_string(),
                            steered: false,
                            thought: None,
                            actions_summary: vec![],
                            timestamp_ms: now_ms(),
                        },
                    );
                    break;
                }
            }

            // 4. Execute batch of actions (Autonomous Mode)
            let os_actions: Vec<AgentAction> = parsed
                .actions
                .iter()
                .filter(|a| a.is_os_input())
                .cloned()
                .collect();
            let had_os_actions = !os_actions.is_empty();

            if had_os_actions && mode_now == AgentMode::Autonomous {
                self.set_status(
                    &app,
                    AgentStatus::Executing,
                    step,
                    format!("Executing {} action(s)", os_actions.len()),
                );

                // Ensure overlay NEVER intercepts simulated clicks while executing input!
                self.executing_input.store(true, Ordering::SeqCst);
                if let Some(overlay_win) = app.get_webview_window("overlay") {
                    let _ = overlay_win.set_ignore_cursor_events(true);
                }

                let speed = self.settings.read().await.mouse_speed;
                let cancel_flag = Arc::clone(&self.coordinator.batch_cancel);
                let bounds: MonitorBounds = frame.monitor;
                let app_for_batch = app.clone();
                let settings_arc = Arc::clone(&self.settings);
                let settings_path = self.settings_path.clone();

                let batch_res = tokio::task::spawn_blocking(move || {
                    let mut driver = EnigoInputDriver::new()?;
                    let outcome = execute_batch(
                        &os_actions,
                        &bounds,
                        speed,
                        &cancel_flag,
                        None,
                        &mut driver,
                        &mut |ev| match ev {
                            BatchEvent::CursorMoved { x, y } => {
                                let _ = app_for_batch.emit("cursor:move", CursorMoveEvent { x, y });
                            }
                            BatchEvent::Clicked { x, y, button } => {
                                let _ = app_for_batch
                                    .emit("cursor:click", CursorClickEvent { x, y, button });
                            }
                            BatchEvent::OverlayStyleChanged { style } => {
                                if let Ok(mut s) = settings_arc.try_write() {
                                    s.overlay_style.merge(&style);
                                    let _ = save_settings(&settings_path, &s);
                                    let _ = app_for_batch
                                        .emit("overlay:style-updated", s.overlay_style.clone());
                                }
                            }
                            BatchEvent::ActionCompleted { .. } => {}
                        },
                    )?;
                    Ok::<BatchOutcome, String>(outcome)
                })
                .await;

                self.executing_input.store(false, Ordering::SeqCst);

                match batch_res {
                    Ok(Ok(BatchOutcome::Cancelled { .. })) => {
                        if self.coordinator.is_aborted() {
                            break;
                        }
                        if self.coordinator.has_pending_steering() {
                            continue;
                        }
                    }
                    Ok(Err(err)) => {
                        let _ = app.emit(
                            "agent:message",
                            AgentMessageEvent {
                                role: "error".to_string(),
                                text: format!("Input error: {err}"),
                                source: "input".to_string(),
                                steered: false,
                                thought: None,
                                actions_summary: vec![],
                                timestamp_ms: now_ms(),
                            },
                        );
                        self.set_status(&app, AgentStatus::Error, step, err);
                        break;
                    }
                    Err(join_err) => {
                        self.set_status(&app, AgentStatus::Error, step, join_err.to_string());
                        break;
                    }
                    Ok(Ok(BatchOutcome::Completed { .. })) => {}
                }
            }

            if parsed.done
                || mode_now == AgentMode::Guide
                || (style_changed && !had_os_actions && parsed.annotations.is_empty())
            {
                if !self.coordinator.has_pending_steering() {
                    break;
                }
            }

            // Brief pause between autonomous perception steps (interruptible by steering/stop)
            tokio::select! {
                _ = step_token.cancelled() => {
                    if self.coordinator.is_aborted() {
                        break;
                    }
                }
                _ = tokio::time::sleep(Duration::from_millis(220)) => {}
            }
        }

        let _ = app.global_shortcut().unregister("Escape");
        self.executing_input.store(false, Ordering::SeqCst);
        self.coordinator.finish_run(run_id);

        if self.snapshot().status != AgentStatus::Error {
            self.set_status(&app, AgentStatus::Idle, 0, "Ready");
        }
    }
}

pub fn current_monitor_bounds_or_default() -> MonitorBounds {
    primary_monitor_bounds().unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn test_mid_flight_steering_cancels_current_step_and_queues_pivot() {
        let coord = SteeringCoordinator::new();
        let run_id = coord.start_run();
        assert!(coord.is_active());
        assert_eq!(run_id, 1);

        let token_before = coord.current_step_token();
        assert!(!token_before.is_cancelled());

        coord.steer("Instead open Terminal".to_string()).await;

        assert!(token_before.is_cancelled(), "in-flight step token must cancel");
        assert!(coord.batch_cancel.load(Ordering::SeqCst), "active batch must cancel");
        assert!(coord.is_active(), "run stays active for redirected direction");
        assert!(!coord.is_aborted(), "steering is not an emergency abort");

        let fresh_token = coord.current_step_token();
        assert!(!fresh_token.is_cancelled());
        assert_eq!(
            coord.pop_steering().as_deref(),
            Some("Instead open Terminal")
        );
    }

    #[tokio::test]
    async fn test_emergency_stop_aborts_everything_and_clears_steering() {
        let coord = SteeringCoordinator::new();
        let _run = coord.start_run();
        let tok = coord.current_step_token();
        let (conf_id, rx) = coord.register_confirmation().await;
        assert!(conf_id >= 1);

        coord.steer("Queued instruction".to_string()).await;
        assert_eq!(rx.await, Ok(false)); // steer cancels pending confirmation

        let tok2 = coord.reset_step_token();
        coord.steer("Another queued".to_string()).await;
        coord.emergency_stop().await;

        assert!(coord.is_aborted());
        assert!(!coord.is_active());
        assert!(tok.is_cancelled());
        assert!(tok2.is_cancelled());
        assert!(!coord.has_pending_steering());
        assert!(coord.pop_steering().is_none());
    }
}
