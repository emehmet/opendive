use serde::{Deserialize, Serialize};

use crate::coords::MonitorBounds;

#[cfg(not(any(target_os = "windows", target_os = "macos")))]
mod linux;
#[cfg(target_os = "macos")]
pub(crate) mod macos;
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

pub const MAX_TEXTS: usize = 20;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct UiTreeSnapshot {
    /// Local-only application scope. Do not include process paths in prompts.
    #[serde(skip)]
    pub app_id: Option<String>,
    pub window_title: String,
    pub platform: String,
    /// Read-only text on screen, such as a result or a status line.
    #[serde(default)]
    pub texts: Vec<String>,
    pub elements: Vec<UiElementSummary>,
    pub capture_ms: u64,
    pub permission_warning: Option<String>,
}

pub fn point_in_bounds(cx: i32, cy: i32, bounds: &MonitorBounds) -> bool {
    let max_x = bounds.origin_x.saturating_add(bounds.width as i32);
    let max_y = bounds.origin_y.saturating_add(bounds.height as i32);
    cx >= bounds.origin_x && cx < max_x && cy >= bounds.origin_y && cy < max_y
}

/// Redacts common secret formats, bearer tokens, and card-like long digit sequences
/// before UI strings are included in model prompts.
pub fn redact_sensitive_text(input: &str) -> String {
    let mut out = String::with_capacity(input.len().min(96));
    let mut words = input.split_whitespace().peekable();
    while let Some(word) = words.next() {
        if !out.is_empty() {
            out.push(' ');
        }
        let lower = word.to_ascii_lowercase();
        if matches!(lower.as_str(), "bearer" | "bearer:") {
            words.next();
        }
        let looks_like_secret = lower.starts_with("sk-")
            || lower.starts_with("aiza")
            || lower.starts_with("ghp_")
            || lower.starts_with("gho_")
            || lower.starts_with("xoxb-")
            || lower.starts_with("bearer");
        let is_digits = |v: &str| {
            v.trim_matches([',', '.', '(', ')'])
                .chars()
                .all(|c| c.is_ascii_digit() || c == '-')
        };
        let mut digit_count = 0;
        let mut groups = 0;
        if is_digits(word) {
            for v in std::iter::once(word)
                .chain(words.clone())
                .take_while(|v| is_digits(v))
            {
                digit_count += v.bytes().filter(u8::is_ascii_digit).count();
                groups += 1;
            }
        }
        let looks_like_card = digit_count >= 13;
        if looks_like_card {
            for _ in 1..groups {
                words.next();
            }
        }
        if looks_like_secret || looks_like_card {
            out.push_str("[REDACTED]");
        } else {
            out.push_str(word);
        }

        if out.chars().count() >= 80 {
            break;
        }
    }

    let chars: Vec<char> = out.chars().collect();
    if chars.len() > 80 {
        let mut s: String = chars[..79].iter().collect();
        s.push('…');
        s
    } else {
        out
    }
}

impl UiTreeSnapshot {
    pub fn format_for_llm(&self) -> String {
        let safe_title = redact_sensitive_text(if self.window_title.is_empty() {
            "Unknown"
        } else {
            &self.window_title
        });

        let mut out = format!("Active Window [{}]: \"{}\"", self.platform, safe_title);

        if let Some(warn) = &self.permission_warning {
            out.push_str(&format!("\nAccessibility warning: {warn}"));
        }

        if !self.texts.is_empty() {
            out.push_str("\nDisplayed text (read-only, exact):");
            for text in self.texts.iter().take(MAX_TEXTS) {
                out.push_str(&format!(
                    "\n- \"{}\"",
                    redact_sensitive_text(&text.replace('\n', " "))
                ));
            }
        }

        if self.elements.is_empty() {
            out.push_str("\nInteractive elements: (none exposed — rely on screenshot vision)");
            return out;
        }

        out.push_str("\nInteractive elements (0-1000 normalized center x,y and size w x h):");
        for el in self.elements.iter().take(60) {
            let focus_tag = if el.focused { " [FOCUSED]" } else { "" };
            let disabled_tag = if !el.enabled { " [DISABLED]" } else { "" };
            let clean_name = redact_sensitive_text(&el.name.replace('\n', " "));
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

pub fn focused_window_center() -> Option<(i32, i32)> {
    #[cfg(target_os = "windows")]
    {
        windows::focused_window_center()
    }
    #[cfg(target_os = "macos")]
    {
        macos::focused_window_center()
    }
    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    {
        linux::focused_window_center()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn redacts_multiword_secrets() {
        assert_eq!(
            redact_sensitive_text("Authorization: Bearer abc123 end"),
            "Authorization: [REDACTED] end"
        );
        assert_eq!(
            redact_sensitive_text("card 4111 1111 1111 1111 ok"),
            "card [REDACTED] ok"
        );
        assert_eq!(redact_sensitive_text("1 2 3"), "1 2 3");
    }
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
            app_id: None,
            window_title: "Browser".to_string(),
            platform: "windows-uia".to_string(),
            texts: Vec::new(),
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
            app_id: None,
            window_title: "".to_string(),
            platform: "macos-ax".to_string(),
            texts: Vec::new(),
            elements: vec![],
            capture_ms: 2,
            permission_warning: Some("Enable Accessibility permission".to_string()),
        };
        let text = snap.format_for_llm();
        assert!(text.contains("Accessibility warning: Enable Accessibility permission"));
        assert!(text.contains("rely on screenshot vision"));
    }

    #[test]
    fn test_redact_sensitive_text_masks_keys_and_cards() {
        assert_eq!(
            redact_sensitive_text("Key sk-proj-1234567890"),
            "Key [REDACTED]"
        );
        assert_eq!(
            redact_sensitive_text("Card 4111-1111-1111-1234"),
            "Card [REDACTED]"
        );
        assert_eq!(redact_sensitive_text("Settings Button"), "Settings Button");
    }
}
