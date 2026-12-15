use std::collections::VecDeque;
use std::time::Instant;

use uiautomation::types::ControlType;
use uiautomation::{UIAutomation, UIElement};

use crate::coords::{rect_to_normalized, MonitorBounds};
use crate::ui_tree::{point_in_bounds, redact_sensitive_text, UiElementSummary, UiTreeSnapshot};

const MAX_NODES_VISITED: usize = 400;
const MAX_COLLECTED: usize = 60;
const MAX_DEPTH: usize = 6;

fn is_interactive_control(ct: ControlType) -> Option<&'static str> {
    match ct {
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

pub fn read_ui_tree(bounds: &MonitorBounds) -> UiTreeSnapshot {
    let started = Instant::now();
    let automation = match UIAutomation::new().or_else(|_| UIAutomation::new_direct()) {
        Ok(a) => a,
        Err(err) => {
            return UiTreeSnapshot {
                window_title: String::new(),
                platform: "windows-uia".to_string(),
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
                window_title: String::new(),
                platform: "windows-uia".to_string(),
                elements: Vec::new(),
                capture_ms: started.elapsed().as_millis() as u64,
                permission_warning: Some(format!("UIAutomation walker error: {err}")),
            };
        }
    };

    let focused = automation.get_focused_element().ok();
    let focused_rid = focused.as_ref().and_then(|e| e.get_runtime_id().ok());

    let mut window_root: Option<UIElement> = focused.clone();
    if let Some(mut cur) = focused {
        for _ in 0..16 {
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

    let root = match window_root.or_else(|| automation.get_root_element().ok()) {
        Some(el) => el,
        None => {
            return UiTreeSnapshot {
                window_title: String::new(),
                platform: "windows-uia".to_string(),
                elements: Vec::new(),
                capture_ms: started.elapsed().as_millis() as u64,
                permission_warning: None,
            };
        }
    };

    let window_title = redact_sensitive_text(&root.get_name().unwrap_or_default());
    let mut elements = Vec::new();
    let mut queue = VecDeque::new();
    queue.push_back((root, 0usize));
    let mut visited = 0usize;

    while let Some((el, depth)) = queue.pop_front() {
        if visited >= MAX_NODES_VISITED || elements.len() >= MAX_COLLECTED {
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

                            if rw > 1 && rh > 1 && point_in_bounds(cx, cy, bounds) {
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
                                        bounds,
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

        if depth < MAX_DEPTH {
            if let Ok(mut child) = walker.get_first_child(&el) {
                queue.push_back((child.clone(), depth + 1));
                let mut sibling_guard = 0usize;
                while sibling_guard < 80 {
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
        window_title,
        platform: "windows-uia".to_string(),
        elements,
        capture_ms: started.elapsed().as_millis() as u64,
        permission_warning: None,
    }
}

/// Returns the focused window center coordinates on Windows so capture targets the same monitor.
pub fn focused_window_center() -> Option<(i32, i32)> {
    let automation = UIAutomation::new().or_else(|_| UIAutomation::new_direct()).ok()?;
    let walker = automation.get_control_view_walker().ok()?;
    let mut cur = automation.get_focused_element().ok()?;
    for _ in 0..16 {
        if let Ok(ControlType::Window) = cur.get_control_type() {
            let rect = cur.get_bounding_rectangle().ok()?;
            let cx = rect.get_left() + (rect.get_right() - rect.get_left()) / 2;
            let cy = rect.get_top() + (rect.get_bottom() - rect.get_top()) / 2;
            return Some((cx, cy));
        }
        cur = walker.get_parent(&cur).ok()?;
    }
    None
}
