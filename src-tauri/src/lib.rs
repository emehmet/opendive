pub mod agent;
pub mod capture;
pub mod coords;
pub mod input;
pub mod keys;
pub mod providers;
pub mod safety;
pub mod schema;
pub mod settings;
pub mod ui_tree;
pub mod ws_bridge;

use std::sync::atomic::AtomicU64;
use std::sync::{Arc, Mutex};

use tauri::{
    AppHandle, Emitter, LogicalSize, Manager, PhysicalPosition, PhysicalSize, State, WebviewWindow,
};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, ShortcutState};
use tokio::sync::RwLock;

use crate::agent::{
    align_overlay_to_bounds, hide_stop_pill, AgentRuntime, AgentSnapshot, KillSwitchStatus,
    OverlayRenderEvent,
};
use crate::capture::primary_monitor_bounds;
use crate::coords::MouseSpeed;
use crate::providers::validate_provider_url;
use crate::schema::{Annotation, AnnotationType, OverlayStyle};
use crate::settings::{
    fallback_settings_path, load_settings, save_settings, AgentMode, AppSettings, OsKeyringStore,
    ProviderKind, PublicSettings, PublicSettingsPatch, SecretStore,
};
use crate::ws_bridge::{start_ws_bridge, BridgeStatus, WsBridge, DEFAULT_BRIDGE_PORT};

pub struct AppState {
    pub settings: Arc<RwLock<AppSettings>>,
    pub settings_path: std::path::PathBuf,
    pub secrets: Arc<dyn SecretStore>,
    pub runtime: Arc<AgentRuntime>,
    pub ws_bridge: Arc<WsBridge>,
    pub kill_switch_status: Arc<Mutex<KillSwitchStatus>>,
}

fn require_window(window: &WebviewWindow, allowed: &[&str]) -> Result<(), String> {
    let label = window.label();
    if allowed.contains(&label) {
        Ok(())
    } else {
        Err(format!(
            "Forbidden: window `{label}` is not authorized for this command"
        ))
    }
}

#[tauri::command]
async fn get_settings(
    window: WebviewWindow,
    state: State<'_, AppState>,
) -> Result<PublicSettings, String> {
    require_window(&window, &["command-bar"])?;
    let guard = state.settings.read().await;
    Ok(guard.to_public(state.secrets.as_ref()))
}

#[tauri::command]
async fn get_overlay_settings(
    window: WebviewWindow,
    state: State<'_, AppState>,
) -> Result<crate::settings::OverlayPublicSettings, String> {
    require_window(&window, &["overlay", "stop-pill", "command-bar"])?;
    Ok(state.settings.read().await.to_overlay_public())
}

#[tauri::command]
async fn save_settings_cmd(
    app: AppHandle,
    window: WebviewWindow,
    state: State<'_, AppState>,
    settings: PublicSettingsPatch,
) -> Result<PublicSettings, String> {
    require_window(&window, &["command-bar"])?;
    validate_provider_url(&settings.openai_base_url).map_err(|e| e.user_safe_message())?;
    validate_provider_url(&settings.ollama_base_url).map_err(|e| e.user_safe_message())?;

    let prev_mode = state.settings.read().await.mode;
    let new_mode = settings.mode;

    let (pub_dto, overlay_pub, style) = {
        let mut guard = state.settings.write().await;
        settings.apply_into(&mut guard);
        save_settings(&state.settings_path, &guard)?;
        (
            guard.to_public(state.secrets.as_ref()),
            guard.to_overlay_public(),
            guard.overlay_style.clone(),
        )
    };

    if prev_mode != AgentMode::Guide && new_mode == AgentMode::Guide {
        state.runtime.switch_to_guide(&app).await;
    } else {
        state
            .runtime
            .coordinator
            .is_autonomous
            .store(new_mode == AgentMode::Autonomous, std::sync::atomic::Ordering::SeqCst);
    }

    let _ = app.emit_to("overlay", "overlay:style-updated", style);
    let _ = app.emit_to("overlay", "overlay:settings-updated", overlay_pub.clone());
    let _ = app.emit_to("stop-pill", "overlay:settings-updated", overlay_pub);
    let _ = app.emit_to("command-bar", "settings:updated", pub_dto.clone());
    Ok(pub_dto)
}

#[tauri::command]
async fn set_api_key(
    app: AppHandle,
    window: WebviewWindow,
    state: State<'_, AppState>,
    provider: ProviderKind,
    api_key: String,
) -> Result<PublicSettings, String> {
    require_window(&window, &["command-bar"])?;
    state.secrets.set_key(provider, &api_key)?;
    let pub_dto = state.settings.read().await.to_public(state.secrets.as_ref());
    let _ = app.emit_to("command-bar", "settings:updated", pub_dto.clone());
    Ok(pub_dto)
}

#[tauri::command]
async fn delete_api_key(
    app: AppHandle,
    window: WebviewWindow,
    state: State<'_, AppState>,
    provider: ProviderKind,
) -> Result<PublicSettings, String> {
    require_window(&window, &["command-bar"])?;
    state.secrets.delete_key(provider)?;
    let pub_dto = state.settings.read().await.to_public(state.secrets.as_ref());
    let _ = app.emit_to("command-bar", "settings:updated", pub_dto.clone());
    Ok(pub_dto)
}

#[tauri::command]
async fn submit_prompt(
    app: AppHandle,
    window: WebviewWindow,
    state: State<'_, AppState>,
    prompt: String,
    source: Option<String>,
) -> Result<bool, String> {
    require_window(&window, &["command-bar"])?;
    let src = source.unwrap_or_else(|| "text".to_string());
    state.runtime.submit_or_steer(app, prompt, src).await
}

#[tauri::command]
async fn steer_agent(
    app: AppHandle,
    window: WebviewWindow,
    state: State<'_, AppState>,
    prompt: String,
    source: Option<String>,
) -> Result<bool, String> {
    require_window(&window, &["command-bar"])?;
    let src = source.unwrap_or_else(|| "text".to_string());
    state.runtime.submit_or_steer(app, prompt, src).await
}

#[tauri::command]
async fn emergency_stop(
    app: AppHandle,
    window: WebviewWindow,
    state: State<'_, AppState>,
) -> Result<(), String> {
    require_window(&window, &["command-bar", "stop-pill", "overlay"])?;
    state
        .runtime
        .emergency_stop(&app, "Emergency stop triggered by user")
        .await;
    Ok(())
}

#[tauri::command]
async fn resolve_confirmation(
    window: WebviewWindow,
    state: State<'_, AppState>,
    id: u64,
    approved: bool,
) -> Result<bool, String> {
    require_window(&window, &["overlay", "command-bar"])?;
    Ok(state
        .runtime
        .coordinator
        .resolve_confirmation(id, approved)
        .await)
}

#[tauri::command]
async fn clear_session(
    app: AppHandle,
    window: WebviewWindow,
    state: State<'_, AppState>,
) -> Result<(), String> {
    require_window(&window, &["command-bar"])?;
    state.runtime.clear_history().await;
    hide_stop_pill(&app);
    let _ = app.emit("overlay:clear", ());
    Ok(())
}

#[tauri::command]
async fn set_mode(
    app: AppHandle,
    window: WebviewWindow,
    state: State<'_, AppState>,
    mode: AgentMode,
) -> Result<PublicSettings, String> {
    require_window(&window, &["command-bar"])?;
    let (pub_dto, overlay_pub) = {
        let mut guard = state.settings.write().await;
        guard.mode = mode;
        save_settings(&state.settings_path, &guard)?;
        (
            guard.to_public(state.secrets.as_ref()),
            guard.to_overlay_public(),
        )
    };
    if mode == AgentMode::Guide {
        state.runtime.switch_to_guide(&app).await;
    } else {
        state.runtime.coordinator.set_mode(AgentMode::Autonomous).await;
    }
    let _ = app.emit_to("overlay", "overlay:settings-updated", overlay_pub.clone());
    let _ = app.emit_to("stop-pill", "overlay:settings-updated", overlay_pub);
    let _ = app.emit_to("command-bar", "settings:updated", pub_dto.clone());
    Ok(pub_dto)
}

#[tauri::command]
async fn set_mouse_speed(
    app: AppHandle,
    window: WebviewWindow,
    state: State<'_, AppState>,
    speed: MouseSpeed,
) -> Result<PublicSettings, String> {
    require_window(&window, &["command-bar"])?;
    let pub_dto = {
        let mut guard = state.settings.write().await;
        guard.mouse_speed = speed;
        save_settings(&state.settings_path, &guard)?;
        guard.to_public(state.secrets.as_ref())
    };
    let _ = app.emit_to("command-bar", "settings:updated", pub_dto.clone());
    Ok(pub_dto)
}

#[tauri::command]
async fn update_overlay_style(
    app: AppHandle,
    window: WebviewWindow,
    state: State<'_, AppState>,
    style: OverlayStyle,
) -> Result<OverlayStyle, String> {
    require_window(&window, &["command-bar"])?;
    let merged = {
        let mut guard = state.settings.write().await;
        guard.overlay_style.merge(&style);
        save_settings(&state.settings_path, &guard)?;
        guard.overlay_style.clone()
    };
    let _ = app.emit_to("overlay", "overlay:style-updated", merged.clone());
    Ok(merged)
}

#[tauri::command]
async fn clear_overlay(app: AppHandle, window: WebviewWindow) -> Result<(), String> {
    require_window(&window, &["command-bar", "overlay"])?;
    let _ = app.emit("overlay:clear", ());
    Ok(())
}

#[tauri::command]
async fn preview_overlay_style(
    app: AppHandle,
    window: WebviewWindow,
    state: State<'_, AppState>,
    style: OverlayStyle,
    language: Option<String>,
) -> Result<OverlayStyle, String> {
    require_window(&window, &["command-bar"])?;
    let (merged, mode, lang) = {
        let mut guard = state.settings.write().await;
        guard.overlay_style.merge(&style);
        save_settings(&state.settings_path, &guard)?;
        (
            guard.overlay_style.clone(),
            guard.mode,
            language.unwrap_or_else(|| guard.language.clone()),
        )
    };
    let preview_text = if lang.eq_ignore_ascii_case("en") {
        "OpenDive Overlay Preview — Style updated live.".to_string()
    } else {
        "OpenDive Overlay Önizleme — Tema ve yazı boyutu güncellendi.".to_string()
    };
    let _ = app.emit_to("overlay", "overlay:style-updated", merged.clone());
    let _ = app.emit_to(
        "overlay",
        "overlay:render",
        OverlayRenderEvent {
            annotations: vec![Annotation {
                kind: AnnotationType::Circle,
                x: 500,
                y: 260,
                w: Some(72),
                h: None,
                x2: None,
                y2: None,
                points: None,
                color: merged.accent_color.clone(),
                label: Some("OpenDive".to_string()),
            }],
            overlay_text: preview_text,
            mode,
            active: false,
        },
    );
    Ok(merged)
}

#[tauri::command]
async fn transcribe_audio(
    window: WebviewWindow,
    state: State<'_, AppState>,
    audio_base64: String,
    mime_type: String,
    engine: Option<String>,
) -> Result<String, String> {
    require_window(&window, &["command-bar"])?;
    let settings = state.settings.read().await.clone();
    state
        .runtime
        .llm_client()
        .transcribe_audio(
            &settings,
            state.secrets.as_ref(),
            &audio_base64,
            &mime_type,
            engine.as_deref(),
        )
        .await
        .map_err(|e| e.user_safe_message())
}

#[tauri::command]
async fn get_bridge_status(
    window: WebviewWindow,
    state: State<'_, AppState>,
) -> Result<BridgeStatus, String> {
    require_window(&window, &["command-bar"])?;
    Ok(state.ws_bridge.status().await)
}

#[tauri::command]
async fn get_agent_snapshot(
    window: WebviewWindow,
    state: State<'_, AppState>,
) -> Result<AgentSnapshot, String> {
    require_window(&window, &["command-bar", "stop-pill"])?;
    Ok(state.runtime.snapshot())
}

#[tauri::command]
async fn get_kill_switch_status(
    window: WebviewWindow,
    state: State<'_, AppState>,
) -> Result<KillSwitchStatus, String> {
    require_window(&window, &["command-bar"])?;
    Ok(state.kill_switch_status.lock().unwrap().clone())
}

#[tauri::command]
fn resize_command_bar(window: WebviewWindow, width: f64, height: f64) -> Result<(), String> {
    require_window(&window, &["command-bar"])?;
    let clamped_w = width.clamp(520.0, 920.0);
    let clamped_h = height.clamp(76.0, 680.0);
    window
        .set_size(LogicalSize::new(clamped_w, clamped_h))
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn toggle_command_bar(app: AppHandle, window: WebviewWindow) -> Result<(), String> {
    require_window(&window, &["command-bar"])?;
    toggle_command_bar_window(&app);
    Ok(())
}

#[tauri::command]
fn hide_command_bar(app: AppHandle, window: WebviewWindow) -> Result<(), String> {
    require_window(&window, &["command-bar"])?;
    if let Some(win) = app.get_webview_window("command-bar") {
        let _ = win.hide();
    }
    Ok(())
}

fn toggle_command_bar_window(app: &AppHandle) {
    if let Some(win) = app.get_webview_window("command-bar") {
        let visible = win.is_visible().unwrap_or(true);
        if visible {
            let _ = win.hide();
        } else {
            let _ = win.show();
            let _ = win.set_focus();
            let _ = app.emit_to("command-bar", "command-bar:focus", ());
        }
    }
}

fn position_overlay_on_primary_monitor(app: &AppHandle) {
    if let Some(overlay) = app.get_webview_window("overlay") {
        let _ = overlay.set_ignore_cursor_events(true);
        if let Ok(Some(mon)) = overlay.primary_monitor() {
            let pos = mon.position();
            let size = mon.size();
            let _ = overlay.set_position(PhysicalPosition::new(pos.x, pos.y));
            let _ = overlay.set_size(PhysicalSize::new(size.width, size.height));
        } else if let Ok(bounds) = primary_monitor_bounds() {
            align_overlay_to_bounds(app, &bounds);
        }
    }
    if let Some(pill) = app.get_webview_window("stop-pill") {
        let _ = pill.hide();
    }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let _ = tracing_subscriber::fmt::try_init();

    tauri::Builder::default()
        .plugin(tauri_plugin_global_shortcut::Builder::new().build())
        .setup(|app| {
            let settings_path = app
                .path()
                .app_config_dir()
                .map(|dir| dir.join("settings.json"))
                .unwrap_or_else(|_| fallback_settings_path());

            let secrets: Arc<dyn SecretStore> = Arc::new(OsKeyringStore);
            let initial_settings = load_settings(&settings_path, secrets.as_ref());
            let initial_autonomous = initial_settings.mode == AgentMode::Autonomous;
            let settings_arc = Arc::new(RwLock::new(initial_settings));

            let (ws_bridge, actual_port) = tauri::async_runtime::block_on(async {
                match start_ws_bridge(DEFAULT_BRIDGE_PORT).await {
                    Ok(res) => res,
                    Err(err) => {
                        tracing::warn!("Default bridge port busy ({err}), binding fallback port");
                        start_ws_bridge(0).await.unwrap_or_else(|_| {
                            (WsBridge::new(DEFAULT_BRIDGE_PORT), DEFAULT_BRIDGE_PORT)
                        })
                    }
                }
            });
            tracing::info!("OpenDive Phase 2 WS Bridge active on ws://127.0.0.1:{actual_port}");

            let last_esc_ms = Arc::new(AtomicU64::new(0));
            let stop_pill_ready = app.get_webview_window("stop-pill").is_some();
            let kill_switch_status = Arc::new(Mutex::new(KillSwitchStatus {
                toggle_shortcut_ok: false,
                global_abort_shortcut_ok: false,
                double_esc_ok: true,
                stop_pill_ready,
            }));

            let runtime = Arc::new(AgentRuntime::new(
                Arc::clone(&settings_arc),
                settings_path.clone(),
                Arc::clone(&secrets),
                Arc::clone(&ws_bridge),
                Arc::clone(&last_esc_ms),
                Arc::clone(&kill_switch_status),
                initial_autonomous,
            ));

            app.manage(AppState {
                settings: settings_arc,
                settings_path,
                secrets,
                runtime: Arc::clone(&runtime),
                ws_bridge,
                kill_switch_status: Arc::clone(&kill_switch_status),
            });

            position_overlay_on_primary_monitor(app.handle());

            // Global Spotlight shortcut: Ctrl+Shift+Space / Cmd+Shift+Space
            let app_toggle = app.handle().clone();
            let toggle_ok = match app.global_shortcut().on_shortcut(
                "CommandOrControl+Shift+Space",
                move |_app, _sc, event| {
                    if event.state == ShortcutState::Pressed {
                        toggle_command_bar_window(&app_toggle);
                    }
                },
            ) {
                Ok(()) => true,
                Err(err) => {
                    tracing::warn!("Could not register CommandOrControl+Shift+Space: {err}");
                    false
                }
            };

            // Global emergency stop shortcut: Ctrl+Shift+X / Cmd+Shift+X
            let app_abort = app.handle().clone();
            let rt_abort = Arc::clone(&runtime);
            let abort_ok = match app.global_shortcut().on_shortcut(
                "CommandOrControl+Shift+X",
                move |_app, _sc, event| {
                    if event.state == ShortcutState::Pressed {
                        let rt = Arc::clone(&rt_abort);
                        let handle = app_abort.clone();
                        tauri::async_runtime::spawn(async move {
                            rt.emergency_stop(&handle, "Global hotkey emergency stop")
                                .await;
                        });
                    }
                },
            ) {
                Ok(()) => true,
                Err(err) => {
                    tracing::warn!("Could not register CommandOrControl+Shift+X: {err}");
                    false
                }
            };

            {
                let mut ks = kill_switch_status.lock().unwrap();
                ks.toggle_shortcut_ok = toggle_ok;
                ks.global_abort_shortcut_ok = abort_ok;
            }

            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            get_settings,
            get_overlay_settings,
            save_settings_cmd,
            set_api_key,
            delete_api_key,
            submit_prompt,
            steer_agent,
            emergency_stop,
            resolve_confirmation,
            clear_session,
            set_mode,
            set_mouse_speed,
            update_overlay_style,
            clear_overlay,
            preview_overlay_style,
            transcribe_audio,
            get_bridge_status,
            get_agent_snapshot,
            get_kill_switch_status,
            resize_command_bar,
            toggle_command_bar,
            hide_command_bar,
        ])
        .run(tauri::generate_context!())
        .expect("error while running OpenDive");
}
