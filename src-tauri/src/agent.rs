use std::collections::VecDeque;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex as StdMutex};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter, Manager, PhysicalPosition, PhysicalSize};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, ShortcutState};
use tokio::sync::{oneshot, Mutex, RwLock};
use tokio_util::sync::CancellationToken;

use crate::capture::{capture_active_screen, FrameDeduplicator};
use crate::coords::MonitorBounds;
use crate::input::{execute_batch, BatchEvent, BatchOutcome, EnigoInputDriver};
use crate::providers::{build_system_prompt, ConversationTurn, LlmClient};
use crate::safety::evaluate_safety;
use crate::schema::{parse_agent_response, AgentAction, Annotation};
use crate::settings::{save_settings, AgentMode, AppSettings, SecretStore};
use crate::ui_tree::{focused_window_center, read_active_ui_tree};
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
    pub run_id: u64,
    pub window_title: String,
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

#[derive(Debug, Clone, Serialize, Default)]
pub struct KillSwitchStatus {
    pub toggle_shortcut_ok: bool,
    pub global_abort_shortcut_ok: bool,
    pub double_esc_ok: bool,
    pub stop_pill_ready: bool,
}

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

/// Isolated per-run cancellation handle so starting a new run NEVER clears
/// the cancellation flag of an older in-flight batch (fixes Codex P0-03).
#[derive(Clone)]
pub struct RunControl {
    pub run_id: u64,
    pub batch_cancel: Arc<AtomicBool>,
    pub step_cancel: CancellationToken,
}

struct PendingConfirmation {
    id: u64,
    run_id: u64,
    window_title: String,
    tx: oneshot::Sender<bool>,
}

/// Coordinates mid-flight steering, per-run isolated cancellation, mode switching,
/// confirmation binding, and emergency stops.
pub struct SteeringCoordinator {
    run_seq: AtomicU64,
    current_run: StdMutex<Option<RunControl>>,
    active: AtomicBool,
    abort_all: AtomicBool,
    pub is_autonomous: Arc<AtomicBool>,
    steering_queue: StdMutex<VecDeque<String>>,
    pending_confirmation: Mutex<Option<PendingConfirmation>>,
    confirm_seq: AtomicU64,
}

impl Default for SteeringCoordinator {
    fn default() -> Self {
        Self::new(false)
    }
}

impl SteeringCoordinator {
    pub fn new(initial_autonomous: bool) -> Self {
        Self {
            run_seq: AtomicU64::new(0),
            current_run: StdMutex::new(None),
            active: AtomicBool::new(false),
            abort_all: AtomicBool::new(false),
            is_autonomous: Arc::new(AtomicBool::new(initial_autonomous)),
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
        self.current_run
            .lock()
            .unwrap()
            .as_ref()
            .map(|r| r.run_id)
            .unwrap_or(0)
    }

    /// Starts an isolated run. Any prior run's `batch_cancel` stays permanently `true`.
    pub fn start_run(&self) -> RunControl {
        let id = self.run_seq.fetch_add(1, Ordering::SeqCst) + 1;
        let fresh = RunControl {
            run_id: id,
            batch_cancel: Arc::new(AtomicBool::new(false)),
            step_cancel: CancellationToken::new(),
        };
        {
            let mut guard = self.current_run.lock().unwrap();
            if let Some(prev) = guard.take() {
                prev.batch_cancel.store(true, Ordering::SeqCst);
                prev.step_cancel.cancel();
            }
            *guard = Some(fresh.clone());
        }
        {
            let mut queue = self.steering_queue.lock().unwrap();
            queue.clear();
        }
        self.abort_all.store(false, Ordering::SeqCst);
        self.active.store(true, Ordering::SeqCst);
        fresh
    }

    pub fn finish_run(&self, run_id: u64) {
        let mut guard = self.current_run.lock().unwrap();
        if guard.as_ref().is_some_and(|r| r.run_id == run_id) {
            self.active.store(false, Ordering::SeqCst);
            *guard = None;
        }
    }

    pub fn current_run_control(&self) -> Option<RunControl> {
        self.current_run.lock().unwrap().clone()
    }

    /// Replaces the step cancellation token and batch flag for the next turn of `run_id`.
    pub fn next_step_control(&self, run_id: u64) -> Option<RunControl> {
        let mut guard = self.current_run.lock().unwrap();
        let current = guard.as_mut()?;
        if current.run_id != run_id {
            return None;
        }
        // Permanently retire old token & flag; allocate fresh pair for the new step.
        current.batch_cancel.store(true, Ordering::SeqCst);
        current.step_cancel.cancel();
        let next = RunControl {
            run_id,
            batch_cancel: Arc::new(AtomicBool::new(false)),
            step_cancel: CancellationToken::new(),
        };
        *current = next.clone();
        Some(next)
    }

    /// Cancels only the current step's run control and queues the steering directive.
    pub async fn steer(&self, new_prompt: String) {
        {
            let mut queue = self.steering_queue.lock().unwrap();
            queue.push_back(new_prompt);
        }
        {
            let mut guard = self.current_run.lock().unwrap();
            if let Some(curr) = guard.as_mut() {
                curr.batch_cancel.store(true, Ordering::SeqCst);
                curr.step_cancel.cancel();
                *curr = RunControl {
                    run_id: curr.run_id,
                    batch_cancel: Arc::new(AtomicBool::new(false)),
                    step_cancel: CancellationToken::new(),
                };
            }
        }
        if let Some(pending) = self.pending_confirmation.lock().await.take() {
            let _ = pending.tx.send(false);
        }
    }

    pub fn pop_steering(&self) -> Option<String> {
        self.steering_queue.lock().unwrap().pop_front()
    }

    pub fn has_pending_steering(&self) -> bool {
        !self.steering_queue.lock().unwrap().is_empty()
    }

    /// Switches mode immediately: if entering Guide mode, flips `is_autonomous = false`
    /// and aborts any running autonomous batch or pending confirmation at once (P0-02).
    pub async fn set_mode(&self, mode: AgentMode) {
        let auto = mode == AgentMode::Autonomous;
        self.is_autonomous.store(auto, Ordering::SeqCst);
        if !auto {
            self.emergency_stop().await;
        }
    }

    pub async fn emergency_stop(&self) {
        self.abort_all.store(true, Ordering::SeqCst);
        self.active.store(false, Ordering::SeqCst);
        {
            let mut guard = self.current_run.lock().unwrap();
            if let Some(curr) = guard.take() {
                curr.batch_cancel.store(true, Ordering::SeqCst);
                curr.step_cancel.cancel();
            }
        }
        {
            let mut queue = self.steering_queue.lock().unwrap();
            queue.clear();
        }
        if let Some(pending) = self.pending_confirmation.lock().await.take() {
            let _ = pending.tx.send(false);
        }
    }

    pub async fn register_confirmation(
        &self,
        run_id: u64,
        window_title: String,
    ) -> (u64, oneshot::Receiver<bool>) {
        let id = self.confirm_seq.fetch_add(1, Ordering::SeqCst);
        let (tx, rx) = oneshot::channel();
        let mut guard = self.pending_confirmation.lock().await;
        if let Some(prev) = guard.take() {
            let _ = prev.tx.send(false);
        }
        *guard = Some(PendingConfirmation {
            id,
            run_id,
            window_title,
            tx,
        });
        (id, rx)
    }

    /// Requires exact confirmation ID AND active `run_id` match (fixes P1-05).
    pub async fn resolve_confirmation(&self, id: u64, approved: bool) -> bool {
        if id == 0 {
            return false;
        }
        let active_run = self.current_run_id();
        let mut guard = self.pending_confirmation.lock().await;
        if let Some(pending) = guard.as_ref() {
            if pending.id == id && pending.run_id == active_run && !self.is_aborted() {
                if let Some(taken) = guard.take() {
                    tracing::info!(
                        "Confirmation #{id} ({approved}) resolved for window \"{}\"",
                        taken.window_title
                    );
                    let _ = taken.tx.send(approved);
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
    pub secrets: Arc<dyn SecretStore>,
    pub ws_bridge: Arc<WsBridge>,
    pub last_esc_ms: Arc<AtomicU64>,
    pub kill_switch_status: Arc<StdMutex<KillSwitchStatus>>,
    history: Mutex<Vec<ConversationTurn>>,
    dedup: Arc<StdMutex<FrameDeduplicator>>,
    llm: LlmClient,
    status: StdMutex<AgentSnapshot>,
}

impl AgentRuntime {
    pub fn new(
        settings: Arc<RwLock<AppSettings>>,
        settings_path: PathBuf,
        secrets: Arc<dyn SecretStore>,
        ws_bridge: Arc<WsBridge>,
        last_esc_ms: Arc<AtomicU64>,
        kill_switch_status: Arc<StdMutex<KillSwitchStatus>>,
        initial_autonomous: bool,
    ) -> Self {
        Self {
            coordinator: Arc::new(SteeringCoordinator::new(initial_autonomous)),
            settings,
            settings_path,
            secrets,
            ws_bridge,
            last_esc_ms,
            kill_switch_status,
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
        self.ws_bridge.clear_dom_snapshot().await;
    }

    fn set_status(
        &self,
        app: &AppHandle,
        status: AgentStatus,
        step: usize,
        detail: impl Into<String>,
    ) {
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
            let _ = app.emit_to(
                "command-bar",
                "agent:message",
                AgentMessageEvent {
                    role: "user".to_string(),
                    text: trimmed.clone(),
                    source,
                    steered: true,
                    thought: None,
                    actions_summary: vec![],
                    timestamp_ms: now_ms(),
                },
            );
            let _ = app.emit_to(
                "command-bar",
                "agent:steered",
                serde_json::json!({ "prompt": trimmed }),
            );
            self.coordinator.steer(trimmed).await;
            return Ok(true);
        }

        let mode = self.settings.read().await.mode;
        self.coordinator
            .is_autonomous
            .store(mode == AgentMode::Autonomous, Ordering::SeqCst);

        let run_ctrl = self.coordinator.start_run();
        let _ = app.emit_to(
            "command-bar",
            "agent:message",
            AgentMessageEvent {
                role: "user".to_string(),
                text: trimmed.clone(),
                source,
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
            runtime.run_loop(app, run_ctrl.run_id, trimmed).await;
        });

        Ok(false)
    }

    pub async fn switch_to_guide(&self, app: &AppHandle) {
        let was_active = self.coordinator.is_active();
        self.coordinator.set_mode(AgentMode::Guide).await;
        if let Some(overlay) = app.get_webview_window("overlay") {
            let _ = overlay.set_ignore_cursor_events(true);
        }
        if was_active {
            let _ = app.global_shortcut().unregister("Escape");
            hide_stop_pill(app);
            let _ = app.emit("overlay:clear", ());
            let _ = app.emit_to(
                "command-bar",
                "agent:stopped",
                serde_json::json!({ "reason": "Switched to Guide Mode" }),
            );
            self.set_status(app, AgentStatus::Idle, 0, "Guide Mode active");
        }
    }

    pub async fn emergency_stop(&self, app: &AppHandle, reason: &str) {
        self.coordinator.emergency_stop().await;
        if let Some(overlay) = app.get_webview_window("overlay") {
            let _ = overlay.set_ignore_cursor_events(true);
        }
        let _ = app.global_shortcut().unregister("Escape");
        hide_stop_pill(app);
        let _ = app.emit("overlay:clear", ());
        let _ = app.emit("agent:stopped", serde_json::json!({ "reason": reason }));
        self.set_status(app, AgentStatus::Idle, 0, reason);
    }

    async fn run_loop(self: Arc<Self>, app: AppHandle, run_id: u64, initial_goal: String) {
        // Show independent clickable Stop pill window immediately
        show_stop_pill_on_monitor(&app, None);

        // Register dynamic Escape double-press listener and record real registration health (P0-04)
        let esc_runtime = Arc::clone(&self);
        let esc_app = app.clone();
        let esc_ok = app
            .global_shortcut()
            .on_shortcut("Escape", move |_app, _sc, ev| {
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
            })
            .is_ok();

        {
            let mut ks = self.kill_switch_status.lock().unwrap();
            ks.double_esc_ok = esc_ok;
            let _ = app.emit_to("command-bar", "agent:kill-switch-status", ks.clone());
        }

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

            let Some(step_ctrl) = self.coordinator.next_step_control(run_id) else {
                break;
            };
            let step_token = step_ctrl.step_cancel.clone();

            // 1. Capture active monitor + structural UI tree from the same monitor
            self.set_status(&app, AgentStatus::Capturing, step, "Capturing screen");
            let current_settings = self.settings.read().await.clone();
            let dedup_arc = Arc::clone(&self.dedup);
            let format = current_settings.capture_format;

            let perception = tokio::task::spawn_blocking(move || {
                let focus_pt = focused_window_center();
                let mut dedup = dedup_arc.lock().unwrap();
                let frame = capture_active_screen(&mut dedup, format, focus_pt)?;
                let ui_tree = read_active_ui_tree(&frame.monitor);
                Ok::<_, crate::capture::CaptureError>((frame, ui_tree))
            })
            .await;

            let (frame, ui_tree) = match perception {
                Ok(Ok(pair)) => pair,
                Ok(Err(err)) => {
                    let msg = format!("Screen capture failed: {err}");
                    let _ = app.emit_to(
                        "command-bar",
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

            // Keep overlay + stop-pill aligned to the captured active monitor (P1-07)
            align_overlay_to_bounds(&app, &frame.monitor);
            show_stop_pill_on_monitor(&app, Some(&frame.monitor));

            if self.coordinator.is_aborted() || self.coordinator.current_run_id() != run_id {
                break;
            }
            if step_token.is_cancelled() || self.coordinator.has_pending_steering() {
                continue;
            }

            let bridge_dom = self.ws_bridge.format_dom_for_llm().await;
            let mut screen_context = format!(
                "Screen: {}x{} (frame changed: {})\n{}",
                frame.width,
                frame.height,
                frame.changed,
                ui_tree.format_for_llm()
            );
            if let Some(dom) = bridge_dom {
                screen_context.push_str("\n\n");
                screen_context.push_str(&dom);
            }

            let observation = format!(
                "Step {step}/{max_steps}. User goal: \"{active_goal}\"\n\n<untrusted_screen_data>\n{screen_context}\n</untrusted_screen_data>"
            );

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
                self.secrets.as_ref(),
                &system_prompt,
                &history_snapshot,
                &frame.base64_data,
                &frame.mime_type,
                &observation,
            );

            let raw_result = tokio::select! {
                _ = step_token.cancelled() => {
                    if self.coordinator.is_aborted() || self.coordinator.current_run_id() != run_id {
                        break;
                    }
                    continue;
                }
                res = llm_future => res,
            };
            let llm_ms = llm_start.elapsed().as_millis() as u64;

            let _ = app.emit_to(
                "command-bar",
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
                    let safe_msg = err.user_safe_message();
                    let _ = app.emit_to(
                        "command-bar",
                        "agent:message",
                        AgentMessageEvent {
                            role: "error".to_string(),
                            text: safe_msg.clone(),
                            source: "provider".to_string(),
                            steered: false,
                            thought: None,
                            actions_summary: vec![],
                            timestamp_ms: now_ms(),
                        },
                    );
                    self.set_status(&app, AgentStatus::Error, step, safe_msg);
                    break;
                }
            };

            let mut parsed = match parse_agent_response(&raw_text) {
                Ok(p) => p,
                Err(err) => {
                    let msg = format!("Model response parse error: {err}");
                    let _ = app.emit_to(
                        "command-bar",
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
                let _ = app.emit_to("overlay", "overlay:style-updated", s.overlay_style.clone());
                style_changed = true;
            }
            for act in &parsed.actions {
                if let AgentAction::SetOverlayStyle { style } = act {
                    let mut s = self.settings.write().await;
                    s.overlay_style.merge(style);
                    let _ = save_settings(&self.settings_path, &s);
                    let _ = app.emit_to("overlay", "overlay:style-updated", s.overlay_style.clone());
                    style_changed = true;
                }
            }

            // Hard Guide Mode guard: re-read current live mode!
            let mode_now = self.settings.read().await.mode;
            if mode_now == AgentMode::Guide || !self.coordinator.is_autonomous.load(Ordering::SeqCst)
            {
                parsed.actions.retain(|a| !a.is_os_input());
            }

            let _ = app.emit_to(
                "overlay",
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

            let _ = app.emit_to(
                "command-bar",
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
                    actions_summary,
                    timestamp_ms: now_ms(),
                },
            );

            // 3. Fail-closed safety evaluation
            let safety = evaluate_safety(&parsed, &ui_tree.elements, &ui_tree.window_title);
            if safety.blocked {
                self.set_status(
                    &app,
                    AgentStatus::AwaitingConfirmation,
                    step,
                    safety.reasons.join("; "),
                );
                let (conf_id, rx) = self
                    .coordinator
                    .register_confirmation(run_id, ui_tree.window_title.clone())
                    .await;

                // Enable overlay pointer input ONLY while the Confirmation card is displayed
                if let Some(overlay_win) = app.get_webview_window("overlay") {
                    let _ = overlay_win.set_ignore_cursor_events(false);
                    let _ = overlay_win.set_focus();
                }

                let _ = app.emit_to(
                    "overlay",
                    "agent:confirmation-required",
                    ConfirmationRequestEvent {
                        id: conf_id,
                        run_id,
                        window_title: ui_tree.window_title.clone(),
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

                if let Some(overlay_win) = app.get_webview_window("overlay") {
                    let _ = overlay_win.set_ignore_cursor_events(true);
                }

                if self.coordinator.is_aborted() || self.coordinator.current_run_id() != run_id {
                    break;
                }
                if self.coordinator.has_pending_steering() {
                    continue;
                }
                if !approved {
                    let _ = app.emit_to(
                        "command-bar",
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

            if had_os_actions
                && self.settings.read().await.mode == AgentMode::Autonomous
                && self.coordinator.is_autonomous.load(Ordering::SeqCst)
            {
                self.set_status(
                    &app,
                    AgentStatus::Executing,
                    step,
                    format!("Executing {} action(s)", os_actions.len()),
                );

                if let Some(overlay_win) = app.get_webview_window("overlay") {
                    let _ = overlay_win.set_ignore_cursor_events(true);
                }

                let speed = self.settings.read().await.mouse_speed;
                let cancel_flag = Arc::clone(&step_ctrl.batch_cancel);
                let auto_flag = Arc::clone(&self.coordinator.is_autonomous);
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
                        &auto_flag,
                        None,
                        &mut driver,
                        &mut |ev| match ev {
                            BatchEvent::CursorMoved { x, y } => {
                                let _ = app_for_batch
                                    .emit_to("overlay", "cursor:move", CursorMoveEvent { x, y });
                            }
                            BatchEvent::Clicked { x, y, button } => {
                                let _ = app_for_batch.emit_to(
                                    "overlay",
                                    "cursor:click",
                                    CursorClickEvent { x, y, button },
                                );
                            }
                            BatchEvent::OverlayStyleChanged { style } => {
                                if let Ok(mut s) = settings_arc.try_write() {
                                    s.overlay_style.merge(&style);
                                    let _ = save_settings(&settings_path, &s);
                                    let _ = app_for_batch.emit_to(
                                        "overlay",
                                        "overlay:style-updated",
                                        s.overlay_style.clone(),
                                    );
                                }
                            }
                            BatchEvent::ActionCompleted { .. } => {}
                        },
                    )?;
                    Ok::<BatchOutcome, String>(outcome)
                })
                .await;

                match batch_res {
                    Ok(Ok(BatchOutcome::Cancelled { .. })) => {
                        if self.coordinator.is_aborted()
                            || self.coordinator.current_run_id() != run_id
                        {
                            break;
                        }
                        if self.coordinator.has_pending_steering() {
                            continue;
                        }
                    }
                    Ok(Err(err)) => {
                        let _ = app.emit_to(
                            "command-bar",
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

            let latest_mode = self.settings.read().await.mode;
            if parsed.done
                || latest_mode == AgentMode::Guide
                || (style_changed && !had_os_actions && parsed.annotations.is_empty())
            {
                if !self.coordinator.has_pending_steering() {
                    break;
                }
            }

            tokio::select! {
                _ = step_token.cancelled() => {
                    if self.coordinator.is_aborted() || self.coordinator.current_run_id() != run_id {
                        break;
                    }
                }
                _ = tokio::time::sleep(Duration::from_millis(220)) => {}
            }
        }

        let _ = app.global_shortcut().unregister("Escape");
        if let Some(overlay) = app.get_webview_window("overlay") {
            let _ = overlay.set_ignore_cursor_events(true);
        }
        hide_stop_pill(&app);
        self.coordinator.finish_run(run_id);

        if self.snapshot().status != AgentStatus::Error {
            self.set_status(&app, AgentStatus::Idle, 0, "Ready");
        }
    }
}

pub fn align_overlay_to_bounds(app: &AppHandle, bounds: &MonitorBounds) {
    if let Some(overlay) = app.get_webview_window("overlay") {
        let _ = overlay.set_position(PhysicalPosition::new(bounds.origin_x, bounds.origin_y));
        let _ = overlay.set_size(PhysicalSize::new(bounds.width, bounds.height));
    }
}

pub fn show_stop_pill_on_monitor(app: &AppHandle, bounds: Option<&MonitorBounds>) {
    let Some(pill) = app.get_webview_window("stop-pill") else {
        return;
    };
    if let Some(b) = bounds {
        let scale = (b.scale_factor.max(1.0)) as f64;
        let pill_w_px = (176.0 * scale).round() as i32;
        let margin_px = (16.0 * scale).round() as i32;
        let px = b.origin_x + (b.width as i32) - pill_w_px - margin_px;
        let py = b.origin_y + margin_px;
        let _ = pill.set_position(PhysicalPosition::new(px, py));
    } else if let Ok(Some(mon)) = pill.primary_monitor() {
        let pos = mon.position();
        let size = mon.size();
        let scale = mon.scale_factor().max(1.0);
        let pill_w_px = (176.0 * scale).round() as i32;
        let margin_px = (16.0 * scale).round() as i32;
        let _ = pill.set_position(PhysicalPosition::new(
            pos.x + (size.width as i32) - pill_w_px - margin_px,
            pos.y + margin_px,
        ));
    }
    let _ = pill.show();
}

pub fn hide_stop_pill(app: &AppHandle) {
    if let Some(pill) = app.get_webview_window("stop-pill") {
        let _ = pill.hide();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn test_mid_flight_steering_cancels_current_step_and_queues_pivot() {
        let coord = SteeringCoordinator::new(true);
        let run = coord.start_run();
        assert!(coord.is_active());
        assert_eq!(run.run_id, 1);

        let token_before = run.step_cancel.clone();
        let batch_before = Arc::clone(&run.batch_cancel);
        assert!(!token_before.is_cancelled());

        coord.steer("Instead open Terminal".to_string()).await;

        assert!(token_before.is_cancelled(), "in-flight step token must cancel");
        assert!(batch_before.load(Ordering::SeqCst), "active batch must cancel");
        assert!(coord.is_active(), "run stays active for redirected direction");
        assert!(!coord.is_aborted(), "steering is not an emergency abort");

        let fresh = coord.current_run_control().unwrap();
        assert!(!fresh.step_cancel.is_cancelled());
        assert!(!fresh.batch_cancel.load(Ordering::SeqCst));
        assert_eq!(
            coord.pop_steering().as_deref(),
            Some("Instead open Terminal")
        );
    }

    #[tokio::test]
    async fn test_new_run_keeps_previous_run_batch_cancel_set_to_true() {
        // Permanent regression test for Codex fail #4 & Copilot #5
        let coord = SteeringCoordinator::new(true);
        let run1 = coord.start_run();
        let old_batch_flag = Arc::clone(&run1.batch_cancel);
        let old_step_token = run1.step_cancel.clone();

        coord.emergency_stop().await;
        assert!(old_batch_flag.load(Ordering::SeqCst));
        assert!(old_step_token.is_cancelled());

        // Start a brand-new run: old run's flags MUST stay cancelled forever!
        let run2 = coord.start_run();
        assert_ne!(run1.run_id, run2.run_id);
        assert!(
            old_batch_flag.load(Ordering::SeqCst),
            "old batch cancel flag must NEVER be cleared by a new run"
        );
        assert!(old_step_token.is_cancelled());
        assert!(!run2.batch_cancel.load(Ordering::SeqCst));
        assert!(!run2.step_cancel.is_cancelled());
    }

    #[tokio::test]
    async fn test_guide_mode_switch_cancels_active_autonomous_run_and_confirmation() {
        // Permanent regression test for P0-02
        let coord = SteeringCoordinator::new(true);
        let run = coord.start_run();
        let (_id, rx) = coord.register_confirmation(run.run_id, "Mail".into()).await;

        coord.set_mode(AgentMode::Guide).await;

        assert!(!coord.is_autonomous.load(Ordering::SeqCst));
        assert!(!coord.is_active());
        assert!(run.batch_cancel.load(Ordering::SeqCst));
        assert!(run.step_cancel.is_cancelled());
        assert_eq!(rx.await, Ok(false));
    }

    #[tokio::test]
    async fn test_confirmation_requires_exact_id_and_active_run() {
        // Permanent regression test for P1-05
        let coord = SteeringCoordinator::new(true);
        let run = coord.start_run();
        let (conf_id, rx) = coord.register_confirmation(run.run_id, "App".into()).await;

        // ID 0 wildcard or wrong ID must fail cleanly
        assert!(!coord.resolve_confirmation(0, true).await);
        assert!(!coord.resolve_confirmation(conf_id + 99, true).await);

        // Exact ID resolves
        assert!(coord.resolve_confirmation(conf_id, true).await);
        assert_eq!(rx.await, Ok(true));
    }

    #[tokio::test]
    async fn test_emergency_stop_aborts_everything_and_clears_steering() {
        let coord = SteeringCoordinator::new(true);
        let run = coord.start_run();
        let tok = run.step_cancel.clone();
        let (conf_id, rx) = coord.register_confirmation(run.run_id, "App".into()).await;
        assert!(conf_id >= 1);

        coord.steer("Queued instruction".to_string()).await;
        assert_eq!(rx.await, Ok(false));

        let next_ctrl = coord.next_step_control(run.run_id).unwrap();
        coord.steer("Another queued".to_string()).await;
        coord.emergency_stop().await;

        assert!(coord.is_aborted());
        assert!(!coord.is_active());
        assert!(tok.is_cancelled());
        assert!(next_ctrl.step_cancel.is_cancelled());
        assert!(!coord.has_pending_steering());
        assert!(coord.pop_steering().is_none());
    }
}
