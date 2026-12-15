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
use crate::platform_win;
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
pub struct AgentErrorEvent {
    pub message: String,
    pub timestamp_ms: u64,
}

#[derive(Debug, Clone, Serialize)]
pub struct AgentReplyEvent {
    pub text: String,
    pub speak: bool,
    pub timestamp_ms: u64,
}

#[derive(Debug, Clone, Serialize)]
pub struct TelemetryEvent {
    pub capture_ms: u64,
    pub ui_tree_ms: u64,
    pub llm_ms: u64,
    pub exec_ms: u64,
    pub payload_kb: usize,
    pub ui_elements: usize,
    pub frame_changed: bool,
    pub window_title: String,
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
    pub detail: String,
}

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

/// Detects simple, single-step "open website" commands (e.g. "youtube aç",
/// "chrome aç youtube'a gir", "github.com aç") so they execute in <50ms via native
/// `open_url` without waiting on UIA or LLM vision roundtrips.
pub fn detect_direct_open_url(prompt: &str) -> Option<(String, String)> {
    let norm = prompt
        .replace('İ', "i")
        .to_lowercase()
        .replace('\u{307}', "");
    let cleaned = norm.trim();
    if cleaned.is_empty() || cleaned.len() > 96 {
        return None;
    }

    // Any multi-step, search, typing, or destructive cue must go through the full vision/safety loop
    const MULTI_STEP_MARKERS: &[&str] = &[
        "ara",
        "search",
        "tıkla",
        "tikla",
        "click",
        "yaz",
        "type",
        "izle",
        "watch",
        "oynat",
        "play",
        "sil",
        "delete",
        "gönder",
        "gonder",
        "send",
        "öde",
        "ode",
        "pay",
        "satın",
        "satin",
        "indir",
        "download",
        "kapat",
        "close",
        "sonra",
        "then",
        "giriş yap",
        "login",
    ];
    if MULTI_STEP_MARKERS.iter().any(|m| cleaned.contains(m)) {
        return None;
    }

    const OPEN_VERBS: &[&str] = &[
        "aç", "ac", "git", "gir", "open", "launch", "visit", "go to", "show",
    ];
    let has_open_verb = OPEN_VERBS.iter().any(|v| cleaned.contains(v));

    // Check explicit http(s) URL token first
    for tok in cleaned.split_whitespace() {
        let stripped = tok.trim_matches(|c: char| !c.is_alphanumeric() && c != ':' && c != '/' && c != '.' && c != '-' && c != '?' && c != '=' && c != '&');
        if stripped.starts_with("https://") || stripped.starts_with("http://") {
            if let Ok(valid) = platform_win::validate_safe_open_url(stripped) {
                return Some((valid.clone(), valid));
            }
        }
    }

    if !has_open_verb {
        return None;
    }

    // Check explicit domain/subdomain (e.g. "github.com aç") before plain-word aliases
    for raw_tok in cleaned.split_whitespace() {
        let stripped = raw_tok
            .trim_start_matches(|c: char| !c.is_ascii_alphanumeric())
            .trim_end_matches(|c: char| !c.is_ascii_alphanumeric() && c != '.' && c != '-' && c != '\'');
        let tok = stripped
            .strip_suffix("'ya")
            .or_else(|| stripped.strip_suffix("'ye"))
            .or_else(|| stripped.strip_suffix("'a"))
            .or_else(|| stripped.strip_suffix("'e"))
            .unwrap_or(stripped)
            .trim_matches('.');
        let labels: Vec<&str> = tok.split('.').collect();
        if labels.len() >= 2 && labels.iter().all(|l| !l.is_empty()) {
            let tld = labels[labels.len() - 1];
            if tld.len() >= 2 && tld.chars().all(|c| c.is_ascii_alphabetic()) {
                let candidate = format!("https://{tok}");
                if let Ok(valid) = platform_win::validate_safe_open_url(&candidate) {
                    return Some((valid, tok.to_string()));
                }
            }
        }
    }

    const SITE_MAP: &[(&[&str], &str, &str)] = &[
        (&["youtube", "youtu.be"], "https://www.youtube.com", "YouTube"),
        (&["gmail"], "https://mail.google.com", "Gmail"),
        (&["google"], "https://www.google.com", "Google"),
        (&["github"], "https://github.com", "GitHub"),
        (&["chatgpt"], "https://chatgpt.com", "ChatGPT"),
        (&["twitter", "x.com"], "https://x.com", "X"),
        (&["reddit"], "https://www.reddit.com", "Reddit"),
        (&["wikipedia", "vikipedi"], "https://tr.wikipedia.org", "Wikipedia"),
        (&["linkedin"], "https://www.linkedin.com", "LinkedIn"),
        (&["netflix"], "https://www.netflix.com", "Netflix"),
        (&["spotify"], "https://open.spotify.com", "Spotify"),
        (&["instagram"], "https://www.instagram.com", "Instagram"),
        (&["twitch"], "https://www.twitch.tv", "Twitch"),
    ];

    for (aliases, url, label) in SITE_MAP {
        if aliases.iter().any(|a| cleaned.contains(a)) {
            return Some(((*url).to_string(), (*label).to_string()));
        }
    }

    None
}

/// Detects simple single-step "open desktop app" voice/text requests (e.g. "paint aç",
/// "Painti aç", "not defteri aç") so they launch in <50ms without UIA or LLM latency.
pub fn detect_direct_launch_app(prompt: &str) -> Option<(String, String)> {
    let norm = prompt
        .replace('İ', "i")
        .to_lowercase()
        .replace('\u{307}', "");
    let cleaned = norm.trim();
    if cleaned.is_empty() || cleaned.len() > 72 {
        return None;
    }

    const MULTI_STEP_SUBSTRS: &[&str] = &[
        "çiz", "ciz", "yaz", "ara", "tıkla", "tikla", "sil", "gönder", "gonder", "öde", "ode",
        "pay", "satın", "satin", "sonra", "then", "draw", "type", "search", "click", "delete",
        "send", "üzerinde",
    ];
    if MULTI_STEP_SUBSTRS.iter().any(|m| cleaned.contains(m)) {
        return None;
    }

    let words: Vec<&str> = cleaned
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .collect();
    if words.iter().any(|w| *w == "ve" || *w == "and" || *w == "then") {
        return None;
    }

    const OPEN_VERBS: &[&str] = &["aç", "ac", "başlat", "baslat", "open", "launch", "start"];
    let has_open_verb = OPEN_VERBS
        .iter()
        .any(|v| cleaned.contains(v) || words.iter().any(|w| *w == *v));
    if !has_open_verb {
        return None;
    }

    const PHRASE_APPS: &[(&[&str], &str, &str)] = &[
        (&["not defter", "notepad"], "notepad", "Not Defteri"),
        (&["hesap makine", "calculator"], "calc", "Hesap Makinesi"),
        (&["dosya gezgin", "explorer", "finder"], "explorer", "Dosya Gezgini"),
        (&["google chrome"], "chrome", "Chrome"),
        (&["microsoft edge", "msedge"], "edge", "Edge"),
        (&["vs code", "vscode", "visual studio code"], "vscode", "VS Code"),
        (&["ekran alıntı", "snipping tool"], "snipping tool", "Ekran Alıntısı"),
        (&["görev yönetici", "task manager"], "task manager", "Görev Yöneticisi"),
    ];
    for (stems, id, label) in PHRASE_APPS {
        if stems.iter().any(|s| cleaned.contains(s)) {
            return Some(((*id).to_string(), (*label).to_string()));
        }
    }

    const WORD_APPS: &[(&[&str], &str, &str)] = &[
        (&["paint", "mspaint", "boya"], "paint", "Paint"),
        (&["calc"], "calc", "Hesap Makinesi"),
        (&["chrome"], "chrome", "Chrome"),
        (&["edge"], "edge", "Edge"),
        (&["firefox"], "firefox", "Firefox"),
        (&["spotify"], "spotify", "Spotify"),
        (&["discord"], "discord", "Discord"),
        (&["word", "winword"], "word", "Word"),
        (&["excel"], "excel", "Excel"),
        (&["powerpoint"], "powerpoint", "PowerPoint"),
        (&["ayarlar", "ayarları", "settings"], "settings", "Ayarlar"),
    ];
    for (prefixes, id, label) in WORD_APPS {
        if words
            .iter()
            .any(|w| prefixes.iter().any(|p| w.starts_with(p)))
        {
            return Some(((*id).to_string(), (*label).to_string()));
        }
    }

    None
}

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

    pub fn next_step_control(&self, run_id: u64) -> Option<RunControl> {
        let mut guard = self.current_run.lock().unwrap();
        let current = guard.as_mut()?;
        if current.run_id != run_id {
            return None;
        }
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
    pub capture_excluded: AtomicBool,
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
        initial_autonomous: bool,
    ) -> Self {
        Self {
            coordinator: Arc::new(SteeringCoordinator::new(initial_autonomous)),
            settings,
            settings_path,
            secrets,
            ws_bridge,
            last_esc_ms,
            capture_excluded: AtomicBool::new(false),
            history: Mutex::new(Vec::new()),
            dedup: Arc::new(StdMutex::new(FrameDeduplicator::new())),
            llm: LlmClient::new(),
            status: StdMutex::new(AgentSnapshot {
                status: AgentStatus::Idle,
                active: false,
                step: 0,
                detail: String::new(),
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
        let detail_str = detail.into();
        let active = !matches!(status, AgentStatus::Idle | AgentStatus::Error);
        {
            let mut guard = self.status.lock().unwrap();
            guard.status = status;
            guard.step = step;
            guard.active = active;
            guard.detail = detail_str.clone();
        }
        let _ = app.emit(
            "agent:status",
            StatusEvent {
                status,
                step,
                detail: detail_str,
                active,
            },
        );
    }

    fn emit_error(&self, app: &AppHandle, step: usize, message: impl Into<String>) {
        let msg = message.into();
        let _ = app.emit_to(
            "command-bar",
            "agent:error",
            AgentErrorEvent {
                message: msg.clone(),
                timestamp_ms: now_ms(),
            },
        );
        self.set_status(app, AgentStatus::Error, step, msg);
    }

    pub async fn submit_or_steer(
        self: &Arc<Self>,
        app: AppHandle,
        prompt: String,
        _source: String,
    ) -> Result<bool, String> {
        let trimmed = prompt.trim().to_string();
        if trimmed.is_empty() {
            return Err("Prompt cannot be empty".to_string());
        }

        if self.coordinator.is_active() {
            let _ = app.emit_to(
                "command-bar",
                "agent:steered",
                serde_json::json!({ "prompt": trimmed }),
            );
            self.coordinator.steer(trimmed).await;
            return Ok(true);
        }

        platform_win::capture_external_foreground();
        let (mode, lang) = {
            let s = self.settings.read().await;
            (s.mode, s.language.clone())
        };
        self.coordinator
            .is_autonomous
            .store(mode == AgentMode::Autonomous, Ordering::SeqCst);

        // Emit immediate <10ms phase update before spawning loop
        let init_detail = if lang.eq_ignore_ascii_case("tr") {
            "Ekran alınıyor...".to_string()
        } else {
            "Capturing screen...".to_string()
        };
        let run_ctrl = self.coordinator.start_run();
        self.set_status(&app, AgentStatus::Capturing, 1, init_detail);

        {
            let mut hist = self.history.lock().await;
            hist.push(ConversationTurn {
                role: "user".to_string(),
                content: trimmed.clone(),
            });
            if hist.len() > 16 {
                let overflow = hist.len() - 16;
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
        if let Some(pill) = app.get_webview_window("command-bar") {
            platform_win::set_window_no_activate(&pill, false);
        }
        let _ = app.emit_to("command-bar", "agent:confirmation-cleared", ());
        if was_active {
            let _ = app.global_shortcut().unregister("Escape");
            let _ = app.emit("overlay:clear", ());
            let _ = app.emit_to(
                "command-bar",
                "agent:stopped",
                serde_json::json!({ "reason": "Switched to Guide Mode" }),
            );
            self.set_status(app, AgentStatus::Idle, 0, "");
        }
    }

    pub async fn emergency_stop(&self, app: &AppHandle, reason: &str) {
        self.coordinator.emergency_stop().await;
        if let Some(pill) = app.get_webview_window("command-bar") {
            platform_win::set_window_no_activate(&pill, false);
        }
        let _ = app.global_shortcut().unregister("Escape");
        let _ = app.emit_to("command-bar", "agent:confirmation-cleared", ());
        let _ = app.emit("overlay:clear", ());
        let _ = app.emit("agent:stopped", serde_json::json!({ "reason": reason }));
        self.set_status(app, AgentStatus::Idle, 0, "");
    }

    async fn run_loop(self: Arc<Self>, app: AppHandle, run_id: u64, initial_goal: String) {
        // Dynamic Escape double-press abort during active runs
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

        // Prevent pill from stealing foreground focus during autonomous cycles
        if let Some(pill) = app.get_webview_window("command-bar") {
            platform_win::set_window_no_activate(&pill, true);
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
            let current_settings = self.settings.read().await.clone();
            let is_tr = current_settings.language.eq_ignore_ascii_case("tr");

            // Fast path (<50ms): simple "open website" or "open app" command skips UIA/LLM!
            if step == 1 && current_settings.mode == AgentMode::Autonomous {
                if let Some((url, site_label)) = detect_direct_open_url(&active_goal) {
                    let phase_msg = if is_tr {
                        format!("{site_label} açılıyor...")
                    } else {
                        format!("Opening {site_label}...")
                    };
                    self.set_status(&app, AgentStatus::Executing, step, phase_msg);
                    let open_res = tokio::task::spawn_blocking(move || {
                        platform_win::open_url_native(&url)
                    })
                    .await;
                    match open_res {
                        Ok(Ok(_)) => {
                            let done_msg = if is_tr {
                                format!("{site_label} açıldı.")
                            } else {
                                format!("Opened {site_label}.")
                            };
                            let _ = app.emit_to(
                                "command-bar",
                                "agent:reply",
                                AgentReplyEvent {
                                    text: done_msg,
                                    speak: true,
                                    timestamp_ms: now_ms(),
                                },
                            );
                            tracing::info!(
                                "OpenDive fast-path open_url completed for {site_label} in <50ms"
                            );
                            break;
                        }
                        Ok(Err(err)) => {
                            self.emit_error(&app, step, err);
                            break;
                        }
                        Err(err) => {
                            self.emit_error(&app, step, err.to_string());
                            break;
                        }
                    }
                } else if let Some((app_id, app_label)) = detect_direct_launch_app(&active_goal) {
                    let phase_msg = if is_tr {
                        format!("{app_label} açılıyor...")
                    } else {
                        format!("Opening {app_label}...")
                    };
                    self.set_status(&app, AgentStatus::Executing, step, phase_msg);
                    let launch_res = tokio::task::spawn_blocking(move || {
                        platform_win::launch_app_native(&app_id)
                    })
                    .await;
                    match launch_res {
                        Ok(Ok(_)) => {
                            let done_msg = if is_tr {
                                format!("{app_label} açıldı.")
                            } else {
                                format!("Opened {app_label}.")
                            };
                            let _ = app.emit_to(
                                "command-bar",
                                "agent:reply",
                                AgentReplyEvent {
                                    text: done_msg,
                                    speak: true,
                                    timestamp_ms: now_ms(),
                                },
                            );
                            tracing::info!(
                                "OpenDive fast-path launch_app completed for {app_label} in <50ms"
                            );
                            break;
                        }
                        Ok(Err(err)) => {
                            self.emit_error(&app, step, err);
                            break;
                        }
                        Err(err) => {
                            self.emit_error(&app, step, err.to_string());
                            break;
                        }
                    }
                }
            }

            // 1. Capture screen + bounded 400ms UIA tree
            self.set_status(
                &app,
                AgentStatus::Capturing,
                step,
                if is_tr {
                    "Ekran alınıyor..."
                } else {
                    "Capturing screen..."
                },
            );

            // If OS lacked capture exclusion (e.g. older Windows/Linux), briefly hide pill without stealing focus
            let temporarily_hidden = if !self.capture_excluded.load(Ordering::SeqCst) {
                if let Some(pill) = app.get_webview_window("command-bar") {
                    let _ = pill.hide();
                    true
                } else {
                    false
                }
            } else {
                false
            };
            if temporarily_hidden {
                tokio::time::sleep(Duration::from_millis(35)).await;
            }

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

            if temporarily_hidden {
                if let Some(pill) = app.get_webview_window("command-bar") {
                    platform_win::set_window_no_activate(&pill, true);
                    let _ = pill.show();
                }
            }

            let (frame, ui_tree) = match perception {
                Ok(Ok(pair)) => pair,
                Ok(Err(err)) => {
                    self.emit_error(&app, step, format!("Ekran yakalama hatası: {err}"));
                    break;
                }
                Err(join_err) => {
                    self.emit_error(&app, step, join_err.to_string());
                    break;
                }
            };

            align_overlay_to_bounds(&app, &frame.monitor);

            if self.coordinator.is_aborted() || self.coordinator.current_run_id() != run_id {
                break;
            }
            if step_token.is_cancelled() || self.coordinator.has_pending_steering() {
                continue;
            }

            let bridge_dom = self.ws_bridge.format_dom_for_llm().await;
            let mut screen_context = format!(
                "Screen: {}x{} (changed: {})\n{}",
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
                "Step {step}/{max_steps}. Goal: \"{active_goal}\"\n\n<untrusted_screen_data>\n{screen_context}\n</untrusted_screen_data>"
            );

            let system_prompt = build_system_prompt(
                current_settings.mode,
                &current_settings.overlay_style,
                &ui_tree.platform,
                &current_settings.language,
                current_settings.confirm_sensitive_actions,
            );
            let history_snapshot = {
                let hist = self.history.lock().await;
                let len = hist.len();
                let start = len.saturating_sub(8);
                hist[start..].to_vec()
            };

            // 2. Call vision LLM
            self.set_status(
                &app,
                AgentStatus::Thinking,
                step,
                if is_tr {
                    "Düşünülüyor..."
                } else {
                    "Thinking..."
                },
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

            let raw_text = match raw_result {
                Ok(t) => t,
                Err(err) => {
                    self.emit_error(&app, step, err.user_safe_message());
                    break;
                }
            };

            let mut parsed = match parse_agent_response(&raw_text) {
                Ok(p) => p,
                Err(first_err) => {
                    let snippet: String = raw_text.chars().take(160).collect();
                    tracing::warn!("Parse error on step {step} ({first_err}): {snippet}");
                    let retry_obs = format!(
                        "{observation}\n\nIMPORTANT: Previous output was invalid JSON ({first_err}). Return ONLY one compact valid JSON object with max 8 actions."
                    );
                    let retry_future = self.llm.call_vision_model(
                        &current_settings,
                        self.secrets.as_ref(),
                        &system_prompt,
                        &history_snapshot,
                        &frame.base64_data,
                        &frame.mime_type,
                        &retry_obs,
                    );
                    let retry_res = tokio::select! {
                        _ = step_token.cancelled() => {
                            if self.coordinator.is_aborted() || self.coordinator.current_run_id() != run_id {
                                break;
                            }
                            continue;
                        }
                        res = retry_future => res,
                    };
                    match retry_res {
                        Ok(retry_text) => match parse_agent_response(&retry_text) {
                            Ok(p) => p,
                            Err(err) => {
                                self.emit_error(
                                    &app,
                                    step,
                                    format!("Yanıt ayrıştırma hatası: {err}"),
                                );
                                break;
                            }
                        },
                        Err(err) => {
                            self.emit_error(&app, step, err.user_safe_message());
                            break;
                        }
                    }
                }
            };

            // Apply and persist overlay style changes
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

            {
                let mut hist = self.history.lock().await;
                hist.push(ConversationTurn {
                    role: "assistant".to_string(),
                    content: serde_json::to_string(&parsed).unwrap_or_else(|_| raw_text.clone()),
                });
            }

            // 3. Optional safety gate (disabled by default for frictionless execution)
            let safety = evaluate_safety(&parsed, &ui_tree.elements, &ui_tree.window_title);
            if current_settings.confirm_sensitive_actions && safety.blocked {
                self.set_status(
                    &app,
                    AgentStatus::AwaitingConfirmation,
                    step,
                    if is_tr {
                        "Onay bekleniyor..."
                    } else {
                        "Awaiting approval..."
                    },
                );
                let (conf_id, rx) = self
                    .coordinator
                    .register_confirmation(run_id, ui_tree.window_title.clone())
                    .await;

                if let Some(pill) = app.get_webview_window("command-bar") {
                    platform_win::set_window_no_activate(&pill, false);
                }

                let _ = app.emit_to(
                    "command-bar",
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
                    _ = tokio::time::sleep(Duration::from_secs(60)) => false,
                    res = rx => res.unwrap_or(false),
                };

                let _ = app.emit_to("command-bar", "agent:confirmation-cleared", ());

                if let Some(pill) = app.get_webview_window("command-bar") {
                    platform_win::set_window_no_activate(&pill, true);
                }

                if self.coordinator.is_aborted() || self.coordinator.current_run_id() != run_id {
                    break;
                }
                if self.coordinator.has_pending_steering() {
                    continue;
                }
                if !approved {
                    break;
                }

                platform_win::restore_external_foreground();
                tokio::time::sleep(Duration::from_millis(50)).await;
            } else if safety.blocked {
                tracing::debug!(
                    "Safety note bypassed because confirm_sensitive_actions=false: {:?}",
                    safety.reasons
                );
            }

            // 4. Execute batch of actions
            let os_actions: Vec<AgentAction> = parsed
                .actions
                .iter()
                .filter(|a| a.is_os_input())
                .cloned()
                .collect();
            let had_os_actions = !os_actions.is_empty();
            let mut exec_ms = 0u64;

            if !parsed.done && !parsed.overlay_text.trim().is_empty() {
                let _ = app.emit_to(
                    "command-bar",
                    "agent:reply",
                    AgentReplyEvent {
                        text: parsed.overlay_text.clone(),
                        speak: false,
                        timestamp_ms: now_ms(),
                    },
                );
            }

            if had_os_actions
                && self.settings.read().await.mode == AgentMode::Autonomous
                && self.coordinator.is_autonomous.load(Ordering::SeqCst)
            {
                let step_label = if !parsed.overlay_text.trim().is_empty() {
                    parsed.overlay_text.clone()
                } else if is_tr {
                    "Uygulanıyor...".to_string()
                } else {
                    "Executing...".to_string()
                };
                self.set_status(&app, AgentStatus::Executing, step, step_label);

                platform_win::restore_external_foreground();
                let exec_start = Instant::now();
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
                            BatchEvent::CursorMoved { .. } | BatchEvent::Clicked { .. } => {}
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

                exec_ms = exec_start.elapsed().as_millis() as u64;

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
                        self.emit_error(&app, step, format!("Girdi hatası: {err}"));
                        break;
                    }
                    Err(join_err) => {
                        self.emit_error(&app, step, join_err.to_string());
                        break;
                    }
                    Ok(Ok(BatchOutcome::Completed { .. })) => {}
                }
            }

            let payload_kb = frame.payload_bytes / 1024;
            tracing::info!(
                "Step {step} timings: capture_ms={} uia_ms={} llm_ms={} exec_ms={} payload_kb={} ui_elements={}",
                frame.capture_ms,
                ui_tree.capture_ms,
                llm_ms,
                exec_ms,
                payload_kb,
                ui_tree.elements.len()
            );

            let _ = app.emit_to(
                "command-bar",
                "agent:telemetry",
                TelemetryEvent {
                    capture_ms: frame.capture_ms,
                    ui_tree_ms: ui_tree.capture_ms,
                    llm_ms,
                    exec_ms,
                    payload_kb,
                    ui_elements: ui_tree.elements.len(),
                    frame_changed: frame.changed,
                    window_title: ui_tree.window_title.clone(),
                },
            );

            let latest_mode = self.settings.read().await.mode;
            let is_final_turn = parsed.done
                || latest_mode == AgentMode::Guide
                || (style_changed && !had_os_actions && parsed.annotations.is_empty());

            if is_final_turn {
                if !parsed.overlay_text.trim().is_empty() {
                    let _ = app.emit_to(
                        "command-bar",
                        "agent:reply",
                        AgentReplyEvent {
                            text: parsed.overlay_text.clone(),
                            speak: true,
                            timestamp_ms: now_ms(),
                        },
                    );
                }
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
                _ = tokio::time::sleep(Duration::from_millis(160)) => {}
            }
        }

        let _ = app.global_shortcut().unregister("Escape");
        let _ = app.emit_to("command-bar", "agent:confirmation-cleared", ());
        if let Some(pill) = app.get_webview_window("command-bar") {
            platform_win::set_window_no_activate(&pill, false);
        }
        self.coordinator.finish_run(run_id);

        if self.snapshot().status != AgentStatus::Error {
            self.set_status(&app, AgentStatus::Idle, 0, "");
        }
    }
}

pub fn align_overlay_to_bounds(app: &AppHandle, bounds: &MonitorBounds) {
    if let Some(overlay) = app.get_webview_window("overlay") {
        let _ = overlay.set_position(PhysicalPosition::new(bounds.origin_x, bounds.origin_y));
        let _ = overlay.set_size(PhysicalSize::new(bounds.width, bounds.height));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_detect_direct_open_url_fast_path() {
        assert_eq!(
            detect_direct_open_url("Chrome aç YouTube'a gir"),
            Some(("https://www.youtube.com".to_string(), "YouTube".to_string()))
        );
        assert_eq!(
            detect_direct_open_url("youtube aç"),
            Some(("https://www.youtube.com".to_string(), "YouTube".to_string()))
        );
        assert_eq!(
            detect_direct_open_url("github.com aç"),
            Some(("https://github.com/".to_string(), "github.com".to_string()))
        );
        assert_eq!(
            detect_direct_open_url("open https://openai.com"),
            Some(("https://openai.com/".to_string(), "https://openai.com/".to_string()))
        );
        // Multi-step or risky commands must NOT use fast-path
        assert!(detect_direct_open_url("youtube aç ve lofi music ara").is_none());
        assert!(detect_direct_open_url("dosyayı sil").is_none());
    }

    #[test]
    fn test_detect_direct_launch_app_fast_path() {
        assert_eq!(
            detect_direct_launch_app("paint aç"),
            Some(("paint".to_string(), "Paint".to_string()))
        );
        assert_eq!(
            detect_direct_launch_app("Painti aç"),
            Some(("paint".to_string(), "Paint".to_string()))
        );
        assert_eq!(
            detect_direct_launch_app("not defteri aç"),
            Some(("notepad".to_string(), "Not Defteri".to_string()))
        );
        assert_eq!(
            detect_direct_launch_app("hesap makinesini aç"),
            Some(("calc".to_string(), "Hesap Makinesi".to_string()))
        );
        assert!(detect_direct_open_url("Chrome aç YouTube'a gir").is_some());
        // Multi-step paint instruction must go to full vision/control loop
        assert!(detect_direct_launch_app("paint aç ve daire çiz").is_none());
        assert!(detect_direct_launch_app("not defterine merhaba yaz").is_none());
    }

    #[tokio::test]
    async fn test_mid_flight_steering_cancels_current_step_and_queues_pivot() {
        let coord = SteeringCoordinator::new(true);
        let run = coord.start_run();
        assert!(coord.is_active());
        assert_eq!(run.run_id, 1);

        let token_before = run.step_cancel.clone();
        let batch_before = Arc::clone(&run.batch_cancel);
        assert!(!token_before.is_cancelled());

        coord.steer("Instead open GitHub".to_string()).await;

        assert!(token_before.is_cancelled());
        assert!(batch_before.load(Ordering::SeqCst));
        assert!(coord.is_active());
        assert!(!coord.is_aborted());

        let fresh = coord.current_run_control().unwrap();
        assert!(!fresh.step_cancel.is_cancelled());
        assert!(!fresh.batch_cancel.load(Ordering::SeqCst));
        assert_eq!(coord.pop_steering().as_deref(), Some("Instead open GitHub"));
    }

    #[tokio::test]
    async fn test_new_run_keeps_previous_run_batch_cancel_set_to_true() {
        let coord = SteeringCoordinator::new(true);
        let run1 = coord.start_run();
        let old_batch_flag = Arc::clone(&run1.batch_cancel);
        let old_step_token = run1.step_cancel.clone();

        coord.emergency_stop().await;
        assert!(old_batch_flag.load(Ordering::SeqCst));
        assert!(old_step_token.is_cancelled());

        let run2 = coord.start_run();
        assert_ne!(run1.run_id, run2.run_id);
        assert!(old_batch_flag.load(Ordering::SeqCst));
        assert!(old_step_token.is_cancelled());
        assert!(!run2.batch_cancel.load(Ordering::SeqCst));
        assert!(!run2.step_cancel.is_cancelled());
    }

    #[tokio::test]
    async fn test_guide_mode_switch_cancels_active_autonomous_run_and_confirmation() {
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
        let coord = SteeringCoordinator::new(true);
        let run = coord.start_run();
        let (conf_id, rx) = coord.register_confirmation(run.run_id, "App".into()).await;

        assert!(!coord.resolve_confirmation(0, true).await);
        assert!(!coord.resolve_confirmation(conf_id + 99, true).await);
        assert!(coord.resolve_confirmation(conf_id, true).await);
        assert_eq!(rx.await, Ok(true));
    }

    #[tokio::test]
    async fn test_confirmation_dropped_on_emergency_stop() {
        let coord = SteeringCoordinator::new(true);
        let run = coord.start_run();
        let (_id, rx) = coord.register_confirmation(run.run_id, "App".into()).await;
        coord.emergency_stop().await;
        assert_eq!(rx.await, Ok(false));
        assert!(!coord.is_active());
    }
}
