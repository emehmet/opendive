use crate::coords::MonitorBounds;
use crate::ui_tree::UiTreeSnapshot;

pub fn read_ui_tree(_bounds: &MonitorBounds) -> UiTreeSnapshot {
    UiTreeSnapshot {
        window_title: String::new(),
        platform: "linux".to_string(),
        elements: Vec::new(),
        capture_ms: 0,
        permission_warning: None,
    }
}
