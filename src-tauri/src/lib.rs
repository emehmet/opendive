pub mod agent;
pub mod capture;
pub mod coords;
pub mod input;
pub mod providers;
pub mod safety;
pub mod schema;
pub mod settings;
pub mod ui_tree;
pub mod ws_bridge;

use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter, Manager, PhysicalPosition, PhysicalSize, State};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, ShortcutState};
use tokio::sync::RwLock;

use crate::agent::{AgentRuntime, AgentSnapshot, OverlayRenderEvent};
use crate::capture::primary_monitor_bounds;
use crate::coords::MouseSpeed;
use crate::schema::{Annotation, AnnotationType, OverlayStyle};
use crate::settings::{
    fallback_settings_path, load_settings, save_settings, AgentMode, AppSettings,
};
use crate::ws_bridge::{start_ws_bridge, BridgeStatus, WsBridge, DEFAULT_BRIDGE_PORT};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LogicalRect {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

impl LogicalRect {
    fn contains(&self, lx: f64, ly: f64) -> bool {
        lx >= self.x && lx <= self.x + self.width && ly >= self.y && ly <= self.y + self.height
    }
}

pub struct AppState {
    pub settings: Arc<RwLock<AppSettings>>,
    pub settings_path: std::path::PathBuf,
    pub runtime: Arc<AgentRuntime>,
    pub ws_bridge: Arc<WsBridge>,
    pub interactive_rects: Arc<Mutex<Vec<LogicalRect>>>,
    pub executing_input: Arc<AtomicBool>,
}

#[tauri::command]
async fn get_settings(state: State<'_, AppState>) -> Result<AppSettings, String> {
    Ok(state.settings.read().await.clone())
}

#[tauri::command]
async fn save_settings_cmd(
    app: AppHandle,
    state: State<'_, AppState>,
    settings: AppSettings,
) -> Result<AppSettings, String> {
    save_settings(&state.settings_path, &settings)?;
    {
        let mut guard = state.settings.write().await;
        *guard = settings.clone();
    }
    let _ = app.emit("overlay:style-updated", settings.overlay_style.clone());
    let _ = app.emit("settings:updated", settings.clone());
    Ok(settings)
}

#[tauri::command]
async fn submit_prompt(
    app: AppHandle,
    state: State<'_, AppState>,
    prompt: String,
    source: Option<String>,
) -> Result<bool, String> {
    let src = source.unwrap_or_else(|| "text".to_string());
    state.runtime.submit_or_steer(app, prompt, src).await
}

#[tauri::command]
async fn steer_agent(
    app: AppHandle,
    state: State<'_, AppState>,
    prompt: String,
    source: Option<String>,
) -> Result<bool, String> {
    let src = source.unwrap_or_else(|| "text".to_string());
    state.runtime.submit_or_steer(app, prompt, src).await
}

#[tauri::command]
async fn emergency_stop(app: AppHandle, state: State<'_, AppState>) -> Result<(), String> {
    state
        .runtime
        .emergency_stop(&app, "Emergency stop triggered by user")
        .await;
    Ok(())
}

#[tauri::command]
async fn resolve_confirmation(
    state: State<'_, AppState>,
    id: u64,
    approved: bool,
) -> Result<bool, String> {
    Ok(state
        .runtime
        .coordinator
        .resolve_confirmation(id, approved)
        .await)
}

#[tauri::command]
async fn clear_session(app: AppHandle, state: State<'_, AppState>) -> Result<(), String> {
    state.runtime.clear_history().await;
    let _ = app.emit("overlay:clear", ());
    Ok(())
}

#[tauri::command]
async fn set_mode(
    app: AppHandle,
    state: State<'_, AppState>,
    mode: AgentMode,
) -> Result<AppSettings, String> {
    let updated = {
        let mut guard = state.settings.write().await;
        guard.mode = mode;
        save_settings(&state.settings_path, &guard)?;
        guard.clone()
    };
    let _ = app.emit("settings:updated", updated.clone());
    Ok(updated)
}

#[tauri::command]
async fn set_mouse_speed(
    app: AppHandle,
    state: State<'_, AppState>,
    speed: MouseSpeed,
) -> Result<AppSettings, String> {
    let updated = {
        let mut guard = state.settings.write().await;
        guard.mouse_speed = speed;
        save_settings(&state.settings_path, &guard)?;
        guard.clone()
    };
    let _ = app.emit("settings:updated", updated.clone());
    Ok(updated)
}

#[tauri::command]
async fn update_overlay_style(
    app: AppHandle,
    state: State<'_, AppState>,
    style: OverlayStyle,
) -> Result<OverlayStyle, String> {
    let merged = {
        let mut guard = state.settings.write().await;
        guard.overlay_style.merge(&style);
        save_settings(&state.settings_path, &guard)?;
        guard.overlay_style.clone()
    };
    let _ = app.emit("overlay:style-updated", merged.clone());
    Ok(merged)
}

#[tauri::command]
async fn clear_overlay(app: AppHandle) -> Result<(), String> {
    let _ = app.emit("overlay:clear", ());
    Ok(())
}

#[tauri::command]
async fn preview_overlay_style(
    app: AppHandle,
    state: State<'_, AppState>,
    style: OverlayStyle,
    language: Option<String>,
) -> Result<OverlayStyle, String> {
    let (merged, mode, lang) = {
        let mut guard = state.settings.write().await;
        guard.overlay_style.merge(&style);
        let _ = save_settings(&state.settings_path, &guard);
        (
            guard.overlay_style.clone(),
            guard.mode,
            language.unwrap_or_else(|| guard.language.clone()),
        )
    };
    let preview_text = if lang.eq_ignore_ascii_case("en") {
        "OpenDive Overlay Preview — Style updated live!".to_string()
    } else {
        "OpenDive Overlay Önizleme — Tema ve yazı boyutu güncellendi!".to_string()
    };
    let _ = app.emit("overlay:style-updated", merged.clone());
    let _ = app.emit(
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
                label: Some("OpenDive Target".to_string()),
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
    state: State<'_, AppState>,
    audio_base64: String,
    mime_type: String,
    engine: Option<String>,
) -> Result<String, String> {
    let settings = state.settings.read().await.clone();
    state
        .runtime
        .llm_client()
        .transcribe_audio(&settings, &audio_base64, &mime_type, engine.as_deref())
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn get_bridge_status(state: State<'_, AppState>) -> Result<BridgeStatus, String> {
    Ok(state.ws_bridge.status().await)
}

#[tauri::command]
async fn get_agent_snapshot(state: State<'_, AppState>) -> Result<AgentSnapshot, String> {
    Ok(state.runtime.snapshot())
}

#[tauri::command]
fn update_overlay_interactive_rects(
    state: State<'_, AppState>,
    rects: Vec<LogicalRect>,
) -> Result<(), String> {
    let mut guard = state.interactive_rects.lock().unwrap();
    *guard = rects;
    Ok(())
}

#[tauri::command]
fn set_overlay_interactive(app: AppHandle, interactive: bool) -> Result<(), String> {
    if let Some(overlay) = app.get_webview_window("overlay") {
        overlay
            .set_ignore_cursor_events(!interactive)
            .map_err(|e| e.to_string())?;
    }
    Ok(())
}

#[tauri::command]
fn toggle_command_bar(app: AppHandle) -> Result<(), String> {
    toggle_command_bar_window(&app);
    Ok(())
}

#[tauri::command]
fn hide_command_bar(app: AppHandle) -> Result<(), String> {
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
            let _ = app.emit("command-bar:focus", ());
        }
    }
}

fn position_overlay_on_primary_monitor(app: &AppHandle) {
    let Some(overlay) = app.get_webview_window("overlay") else {
        return;
    };
    let _ = overlay.set_ignore_cursor_events(true);

    if let Ok(Some(mon)) = overlay.primary_monitor() {
        let pos = mon.position();
        let size = mon.size();
        let _ = overlay.set_position(PhysicalPosition::new(pos.x, pos.y));
        let _ = overlay.set_size(PhysicalSize::new(size.width, size.height));
    } else if let Ok(bounds) = primary_monitor_bounds() {
        let _ = overlay.set_position(PhysicalPosition::new(bounds.origin_x, bounds.origin_y));
        let _ = overlay.set_size(PhysicalSize::new(bounds.width, bounds.height));
    }
}

fn spawn_overlay_hit_tester(
    app: AppHandle,
    rects: Arc<Mutex<Vec<LogicalRect>>>,
    executing_input: Arc<AtomicBool>,
) {
    std::thread::spawn(move || {
        let mut last_ignore = true;
        loop {
            std::thread::sleep(Duration::from_millis(45));
            let Some(overlay) = app.get_webview_window("overlay") else {
                break;
            };

            let force_ignore = executing_input.load(Ordering::SeqCst);
            let should_ignore = if force_ignore {
                true
            } else {
                let rect_list = rects.lock().unwrap().clone();
                if rect_list.is_empty() {
                    true
                } else if let (Ok(cursor), Ok(pos), Ok(scale)) = (
                    overlay.cursor_position(),
                    overlay.outer_position(),
                    overlay.scale_factor(),
                ) {
                    let scale = scale.max(0.5);
                    let lx = (cursor.x - pos.x as f64) / scale;
                    let ly = (cursor.y - pos.y as f64) / scale;
                    !rect_list.iter().any(|r| r.contains(lx, ly))
                } else {
                    true
                }
            };

            if should_ignore != last_ignore {
                let _ = overlay.set_ignore_cursor_events(should_ignore);
                last_ignore = should_ignore;
            }
        }
    });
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

            let initial_settings = load_settings(&settings_path);
            let settings_arc = Arc::new(RwLock::new(initial_settings));

            let (ws_bridge, actual_port) = tauri::async_runtime::block_on(async {
                match start_ws_bridge(DEFAULT_BRIDGE_PORT).await {
                    Ok(res) => res,
                    Err(err) => {
                        tracing::warn!("Default bridge port busy ({err}), binding fallback port");
                        start_ws_bridge(0)
                            .await
                            .unwrap_or_else(|_| (WsBridge::new(DEFAULT_BRIDGE_PORT), DEFAULT_BRIDGE_PORT))
                    }
                }
            });
            tracing::info!("OpenDive Phase 2 WS Bridge active on ws://127.0.0.1:{actual_port}");

            let executing_input = Arc::new(AtomicBool::new(false));
            let last_esc_ms = Arc::new(AtomicU64::new(0));
            let interactive_rects = Arc::new(Mutex::new(Vec::new()));

            let runtime = Arc::new(AgentRuntime::new(
                Arc::clone(&settings_arc),
                settings_path.clone(),
                Arc::clone(&ws_bridge),
                Arc::clone(&executing_input),
                Arc::clone(&last_esc_ms),
            ));

            app.manage(AppState {
                settings: settings_arc,
                settings_path,
                runtime: Arc::clone(&runtime),
                ws_bridge,
                interactive_rects: Arc::clone(&interactive_rects),
                executing_input: Arc::clone(&executing_input),
            });

            position_overlay_on_primary_monitor(app.handle());
            spawn_overlay_hit_tester(app.handle().clone(), interactive_rects, executing_input);

            // Global Spotlight shortcut: Ctrl+Shift+Space / Cmd+Shift+Space
            let app_toggle = app.handle().clone();
            if let Err(err) = app.global_shortcut().on_shortcut(
                "CommandOrControl+Shift+Space",
                move |_app, _sc, event| {
                    if event.state == ShortcutState::Pressed {
                        toggle_command_bar_window(&app_toggle);
                    }
                },
            ) {
                tracing::warn!("Could not register CommandOrControl+Shift+Space: {err}");
            }

            // Global emergency stop shortcut: Ctrl+Shift+X / Cmd+Shift+X
            let app_abort = app.handle().clone();
            let rt_abort = Arc::clone(&runtime);
            if let Err(err) = app.global_shortcut().on_shortcut(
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
                tracing::warn!("Could not register CommandOrControl+Shift+X: {err}");
            }

            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            get_settings,
            save_settings_cmd,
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
            update_overlay_interactive_rects,
            set_overlay_interactive,
            toggle_command_bar,
            hide_command_bar,
        ])
        .run(tauri::generate_context!())
        .expect("error while running OpenDive");
}
