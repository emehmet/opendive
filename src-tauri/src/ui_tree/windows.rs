use std::collections::VecDeque;
use std::sync::mpsc;
use std::time::{Duration, Instant};

use uiautomation::types::{ControlType, Handle};
use uiautomation::{UIAutomation, UIElement};

use crate::coords::{rect_to_normalized, MonitorBounds};
use crate::platform_win;
use crate::ui_tree::{point_in_bounds, redact_sensitive_text, UiElementSummary, UiTreeSnapshot};

const MAX_NODES_VISITED: usize = 160;
const MAX_COLLECTED: usize = 48;
const MAX_DEPTH: usize = 9;
const LOOP_DEADLINE_MS: u64 = 180;
const HARD_TIMEOUT_MS: u64 = 210;

fn is_interactive_control(ct: ControlType) -> Option<&'static str> {
    match ct {
        ControlType::Image => Some("Image"),
        ControlType::Button => Some("Button"),
        ControlType::Edit => Some("Edit"),
        ControlType::ComboBox => Some("ComboBox"),
        ControlType::CheckBox => Some("CheckBox"),
        ControlType::RadioButton => Some("RadioButton"),
        ControlType::Hyperlink => Some("Link"),
        ControlType::MenuItem => Some("MenuItem"),
        ControlType::MenuBar => Some("MenuBar"),
        ControlType::TabItem => Some("Tab"),
        ControlType::ListItem => Some("ListItem"),
        ControlType::TreeItem => Some("TreeItem"),
        ControlType::Slider => Some("Slider"),
        ControlType::SplitButton => Some("SplitButton"),
        ControlType::ToolBar => Some("ToolBar"),
        ControlType::Document => Some("Document"),
        _ => None,
    }
}

fn read_ui_tree_inner(bounds: MonitorBounds) -> UiTreeSnapshot {
    let started = Instant::now();
    let deadline = Duration::from_millis(LOOP_DEADLINE_MS);

    let automation = match UIAutomation::new().or_else(|_| UIAutomation::new_direct()) {
        Ok(a) => a,
        Err(err) => {
            return UiTreeSnapshot {
                app_id: None,
                window_title: String::new(),
                platform: "windows-uia".to_string(),
                texts: Vec::new(),
                elements: Vec::new(),
                capture_ms: started.elapsed().as_millis() as u64,
                permission_warning: Some(format!("UIAutomation init error: {err}")),
            };
        }
    };

    let walker = match automation.get_control_view_walker() {
        Ok(w) => w,
        Err(err) => {
            return UiTreeSnapshot {
                app_id: None,
                window_title: String::new(),
                platform: "windows-uia".to_string(),
                texts: Vec::new(),
                elements: Vec::new(),
                capture_ms: started.elapsed().as_millis() as u64,
                permission_warning: Some(format!("UIAutomation walker error: {err}")),
            };
        }
    };

    let own_pid = std::process::id();
    let focused = automation.get_focused_element().ok();
    let focused_is_own = focused
        .as_ref()
        .and_then(|e| e.get_process_id().ok())
        .is_some_and(|pid| pid == own_pid);

    let focused_rid = if focused_is_own {
        None
    } else {
        focused.as_ref().and_then(|e| e.get_runtime_id().ok())
    };

    // Never inspect OpenDive's own capsule/overlay window; fall back to tracked external HWND!
    let mut window_root: Option<UIElement> = None;
    if focused_is_own {
        if let Some(ext_hwnd) = platform_win::last_external_hwnd() {
            window_root = automation.element_from_handle(Handle::from(ext_hwnd)).ok();
        }
    } else if let Some(mut cur) = focused {
        for _ in 0..12 {
            if started.elapsed() >= deadline {
                break;
            }
            if let Ok(ControlType::Window) = cur.get_control_type() {
                window_root = Some(cur);
                break;
            }
            match walker.get_parent(&cur) {
                Ok(parent) => {
                    window_root = Some(parent.clone());
                    cur = parent;
                }
                Err(_) => break,
            }
        }
    }

    if window_root.is_none() {
        if let Some(ext_hwnd) = platform_win::last_external_hwnd() {
            window_root = automation.element_from_handle(Handle::from(ext_hwnd)).ok();
        }
    }

    let root = match window_root {
        Some(el) => el,
        None => {
            return UiTreeSnapshot {
                app_id: None,
                window_title: String::new(),
                platform: "windows-uia".to_string(),
                texts: Vec::new(),
                elements: Vec::new(),
                capture_ms: started.elapsed().as_millis() as u64,
                permission_warning: None,
            };
        }
    };

    // Extra safety check: skip if root belongs to OpenDive PID
    if root.get_process_id().ok() == Some(own_pid) {
        return UiTreeSnapshot {
            app_id: None,
            window_title: String::new(),
            platform: "windows-uia".to_string(),
            texts: Vec::new(),
            elements: Vec::new(),
            capture_ms: started.elapsed().as_millis() as u64,
            permission_warning: None,
        };
    }

    let app_id = root
        .get_process_id()
        .ok()
        .and_then(platform_win::process_image);
    let window_title = redact_sensitive_text(&root.get_name().unwrap_or_default());
    let mut elements = Vec::new();
    let mut queue = VecDeque::new();
    queue.push_back((root, 0usize));
    let mut visited = 0usize;

    while let Some((el, depth)) = queue.pop_front() {
        if visited >= MAX_NODES_VISITED
            || elements.len() >= MAX_COLLECTED
            || started.elapsed() >= deadline
        {
            break;
        }
        visited += 1;

        if depth > 0 {
            let offscreen = el.is_offscreen().unwrap_or(false);
            let is_password = el.is_password().unwrap_or(false);
            if !offscreen && !is_password {
                if let Ok(ct) = el.get_control_type() {
                    if let Some(role) = is_interactive_control(ct) {
                        if let Ok(rect) = el.get_bounding_rectangle() {
                            let rw = rect.get_right() - rect.get_left();
                            let rh = rect.get_bottom() - rect.get_top();
                            let cx = rect.get_left() + rw / 2;
                            let cy = rect.get_top() + rh / 2;

                            if rw > 1 && rh > 1 && point_in_bounds(cx, cy, &bounds) {
                                let raw_name = el.get_name().unwrap_or_default().trim().to_string();
                                let name = redact_sensitive_text(&raw_name);
                                let enabled = el.is_enabled().unwrap_or(true);
                                let el_rid = el.get_runtime_id().ok();
                                let is_focused = el.has_keyboard_focus().unwrap_or(false)
                                    || (focused_rid.is_some() && el_rid == focused_rid);

                                if !name.is_empty()
                                    || matches!(ct, ControlType::Edit | ControlType::Document)
                                {
                                    let (x, y, w, h) = rect_to_normalized(
                                        rect.get_left(),
                                        rect.get_top(),
                                        rect.get_right(),
                                        rect.get_bottom(),
                                        &bounds,
                                    );
                                    elements.push(UiElementSummary {
                                        id: elements.len(),
                                        role: role.to_string(),
                                        name,
                                        x,
                                        y,
                                        w,
                                        h,
                                        enabled,
                                        focused: is_focused,
                                    });
                                }
                            }
                        }
                    }
                }
            }
        }

        if depth < MAX_DEPTH && started.elapsed() < deadline {
            if let Ok(mut child) = walker.get_first_child(&el) {
                queue.push_back((child.clone(), depth + 1));
                let mut sibling_guard = 0usize;
                while sibling_guard < 45 && started.elapsed() < deadline {
                    sibling_guard += 1;
                    match walker.get_next_sibling(&child) {
                        Ok(next) => {
                            queue.push_back((next.clone(), depth + 1));
                            child = next;
                        }
                        Err(_) => break,
                    }
                }
            }
        }
    }

    UiTreeSnapshot {
        app_id,
        window_title,
        platform: "windows-uia".to_string(),
        texts: Vec::new(),
        elements,
        capture_ms: started.elapsed().as_millis() as u64,
        permission_warning: None,
    }
}

// A timeout stops waiting, but cannot terminate a blocked COM call.
static SCANNING: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
struct ScanGuard;
impl Drop for ScanGuard {
    fn drop(&mut self) {
        SCANNING.store(false, std::sync::atomic::Ordering::Release);
    }
}
/// Bound both the wait time and the number of outstanding UIA workers.
pub fn read_ui_tree(bounds: &MonitorBounds) -> UiTreeSnapshot {
    let started = Instant::now();
    if SCANNING.swap(true, std::sync::atomic::Ordering::AcqRel) {
        return UiTreeSnapshot {
            app_id: None,
            window_title: String::new(),
            platform: "windows-uia".into(),
            texts: Vec::new(),
            elements: vec![],
            capture_ms: 0,
            permission_warning: Some("UI Automation still busy".into()),
        };
    }
    let bounds_copy = *bounds;
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let _guard = ScanGuard;
        let snap = read_ui_tree_inner(bounds_copy);
        let _ = tx.send(snap);
    });

    match rx.recv_timeout(Duration::from_millis(HARD_TIMEOUT_MS)) {
        Ok(snap) => snap,
        Err(_) => {
            tracing::warn!("Windows UIAutomation timed out after {HARD_TIMEOUT_MS}ms; continuing with vision only");
            UiTreeSnapshot {
                app_id: None,
                window_title: String::new(),
                platform: "windows-uia".to_string(),
                texts: Vec::new(),
                elements: Vec::new(),
                capture_ms: started.elapsed().as_millis() as u64,
                permission_warning: None,
            }
        }
    }
}

/// Returns the active external window center coordinates on Windows.
pub fn focused_window_center() -> Option<(i32, i32)> {
    platform_win::external_window_center()
}
