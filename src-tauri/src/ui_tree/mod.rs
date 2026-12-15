use serde::{Deserialize, Serialize};

use crate::coords::MonitorBounds;

#[cfg(not(any(target_os = "windows", target_os = "macos")))]
mod linux;
#[cfg(target_os = "macos")]
mod macos;
#[cfg(target_os = "windows")]
mod windows;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct UiElementSummary {
    pub id: usize,
    pub role: String,
    pub name: String,
    pub x: u16,
    pub y: u16,
    pub w: u16,
    pub h: u16,
    pub enabled: bool,
    pub focused: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct UiTreeSnapshot {
    pub window_title: String,
    pub platform: String,
    pub elements: Vec<UiElementSummary>,
    pub capture_ms: u64,
    pub permission_warning: Option<String>,
}

impl UiTreeSnapshot {
    pub fn format_for_llm(&self) -> String {
        let mut out = format!(
            "Active Window [{}]: \"{}\"",
            self.platform,
            if self.window_title.is_empty() {
                "Unknown"
            } else {
                &self.window_title
            }
        );

        if let Some(warn) = &self.permission_warning {
            out.push_str(&format!("\nAccessibility warning: {warn}"));
        }

        if self.elements.is_empty() {
            out.push_str("\nInteractive elements: (none exposed — rely on screenshot vision)");
            return out;
        }

        out.push_str("\nInteractive elements (0-1000 normalized center x,y and size w x h):");
        for el in self.elements.iter().take(60) {
            let focus_tag = if el.focused { " [FOCUSED]" } else { "" };
            let disabled_tag = if !el.enabled { " [DISABLED]" } else { "" };
            let clean_name = el.name.replace('\n', " ");
            out.push_str(&format!(
                "\n- #{} [{}] \"{}\" @ ({},{}) {}x{}{}{}",
                el.id, el.role, clean_name, el.x, el.y, el.w, el.h, focus_tag, disabled_tag
            ));
        }

        out
    }
}

pub fn read_active_ui_tree(bounds: &MonitorBounds) -> UiTreeSnapshot {
    #[cfg(target_os = "windows")]
    {
        windows::read_ui_tree(bounds)
    }
    #[cfg(target_os = "macos")]
    {
        macos::read_ui_tree(bounds)
    }
    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    {
        linux::read_ui_tree(bounds)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_format_for_llm_includes_elements_and_caps_at_60() {
        let elements: Vec<UiElementSummary> = (0..75)
            .map(|i| UiElementSummary {
                id: i,
                role: "Button".to_string(),
                name: format!("Action {i}"),
                x: 100,
                y: 200,
                w: 50,
                h: 30,
                enabled: i % 2 == 0,
                focused: i == 0,
            })
            .collect();

        let snap = UiTreeSnapshot {
            window_title: "Browser".to_string(),
            platform: "windows-uia".to_string(),
            elements,
            capture_ms: 8,
            permission_warning: None,
        };

        let text = snap.format_for_llm();
        assert!(text.contains("Active Window [windows-uia]: \"Browser\""));
        assert!(text.contains("#0 [Button] \"Action 0\" @ (100,200) 50x30 [FOCUSED]"));
        assert!(text.contains("#1 [Button] \"Action 1\" @ (100,200) 50x30 [DISABLED]"));
        assert!(text.contains("#59 "));
        assert!(!text.contains("#60 "));
    }

    #[test]
    fn test_format_for_llm_empty_snapshot() {
        let snap = UiTreeSnapshot {
            window_title: "".to_string(),
            platform: "macos-ax".to_string(),
            elements: vec![],
            capture_ms: 2,
            permission_warning: Some("Enable Accessibility permission".to_string()),
        };
        let text = snap.format_for_llm();
        assert!(text.contains("Accessibility warning: Enable Accessibility permission"));
        assert!(text.contains("rely on screenshot vision"));
    }
}
