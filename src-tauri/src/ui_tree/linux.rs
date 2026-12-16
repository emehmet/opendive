use crate::coords::MonitorBounds;
use crate::ui_tree::UiTreeSnapshot;

pub fn read_ui_tree(_bounds: &MonitorBounds) -> UiTreeSnapshot {
    UiTreeSnapshot {
        app_id: None,
        window_title: String::new(),
        platform: "linux".to_string(),
        texts: Vec::new(),
        elements: Vec::new(),
        capture_ms: 0,
        permission_warning: None,
    }
}

pub fn focused_window_center() -> Option<(i32, i32)> {
    None
}
