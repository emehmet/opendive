use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

use crate::schema::{AgentAction, AgentTurnResponse};
use crate::ui_tree::UiElementSummary;

const RISKY_TOKENS: &[&str] = &[
    "send",
    "delete",
    "remove",
    "pay",
    "purchase",
    "buy",
    "checkout",
    "submit",
    "format",
    "erase",
    "wipe",
    "destroy",
    "uninstall",
    "transfer",
    "publish",
    "shutdown",
    "restart",
    "gönder",
    "sil",
    "kaldır",
    "öde",
    "formatla",
    "biçimlendir",
    "havale",
    "yayınla",
];

const RISKY_PHRASES: &[&str] = &[
    "satın al",
    "place order",
    "confirm order",
    "rm -rf",
    "del /f",
    "drop table",
    "drop database",
];

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct SafetyEvaluation {
    pub blocked: bool,
    pub reasons: Vec<String>,
    pub matched_keywords: Vec<String>,
}

fn normalize_text(input: &str) -> String {
    let pre = input.replace('İ', "i");
    pre.to_lowercase().replace('\u{307}', "")
}

fn tokenize_words(normalized: &str) -> Vec<String> {
    let mut tokens = Vec::new();
    let mut cur = String::new();
    for ch in normalized.chars() {
        if ch.is_alphanumeric() {
            cur.push(ch);
        } else if !cur.is_empty() {
            tokens.push(std::mem::take(&mut cur));
        }
    }
    if !cur.is_empty() {
        tokens.push(cur);
    }
    tokens
}

fn scan_text_for_risks(text: &str, matches: &mut BTreeSet<String>) {
    if text.trim().is_empty() {
        return;
    }
    let norm = normalize_text(text);
    let words = tokenize_words(&norm);

    for &kw in RISKY_TOKENS {
        if words.iter().any(|w| w == kw) {
            matches.insert(kw.to_string());
        }
    }

    let collapsed = words.join(" ");
    for &phrase in RISKY_PHRASES {
        if norm.contains(phrase) || collapsed.contains(phrase) {
            matches.insert(phrase.to_string());
        }
    }
}

fn is_dangerous_hotkey(keys: &[String]) -> Option<String> {
    let normalized: Vec<String> = keys
        .iter()
        .map(|k| normalize_text(k.trim()))
        .filter(|k| !k.is_empty())
        .collect();

    let has = |targets: &[&str]| normalized.iter().any(|k| targets.contains(&k.as_str()));

    if has(&["alt", "option"]) && has(&["f4"]) {
        return Some("alt+f4".to_string());
    }
    if has(&["cmd", "command", "meta", "super"]) && has(&["q"]) {
        return Some("cmd+q".to_string());
    }
    if has(&["shift"]) && has(&["delete", "del"]) {
        return Some("shift+delete".to_string());
    }
    None
}

fn is_near_ui_element(x: u16, y: u16, el: &UiElementSummary) -> bool {
    let dx = (x as i32 - el.x as i32).abs();
    let dy = (y as i32 - el.y as i32).abs();
    let half_w = (el.w as i32 / 2).max(35);
    let half_h = (el.h as i32 / 2).max(25);
    (dx <= half_w && dy <= half_h) || (dx <= 45 && dy <= 45)
}

/// Evaluates whether the AI turn response contains sensitive/destructive operations
/// that must pause for explicit 1-click user confirmation.
pub fn evaluate_safety(
    response: &AgentTurnResponse,
    ui_elements: &[UiElementSummary],
) -> SafetyEvaluation {
    let mut reasons = Vec::new();
    let mut matched = BTreeSet::new();

    if response.requires_confirmation {
        let reason = response
            .confirmation_reason
            .clone()
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| "Model requested explicit user confirmation".to_string());
        reasons.push(reason);
    }

    let has_os_input = response.actions.iter().any(|a| a.is_os_input());

    for action in &response.actions {
        match action {
            AgentAction::AskConfirm { message, reason } => {
                let text = reason
                    .as_deref()
                    .filter(|s| !s.trim().is_empty())
                    .or_else(|| {
                        if message.trim().is_empty() {
                            None
                        } else {
                            Some(message.as_str())
                        }
                    })
                    .unwrap_or("AskConfirm action requested");
                reasons.push(text.to_string());
                matched.insert("ask_confirm".to_string());
            }
            AgentAction::Click { x, y, label, .. }
            | AgentAction::DoubleClick { x, y, label }
            | AgentAction::RightClick { x, y, label } => {
                if let Some(lbl) = label {
                    scan_text_for_risks(lbl, &mut matched);
                }
                for el in ui_elements {
                    if is_near_ui_element(*x, *y, el) {
                        scan_text_for_risks(&el.name, &mut matched);
                    }
                }
            }
            AgentAction::DragDrop {
                from_x,
                from_y,
                to_x,
                to_y,
                label,
            } => {
                if let Some(lbl) = label {
                    scan_text_for_risks(lbl, &mut matched);
                }
                for el in ui_elements {
                    if is_near_ui_element(*from_x, *from_y, el)
                        || is_near_ui_element(*to_x, *to_y, el)
                    {
                        scan_text_for_risks(&el.name, &mut matched);
                    }
                }
            }
            AgentAction::TypeText { text, submit } => {
                scan_text_for_risks(text, &mut matched);
                if *submit && (text.to_lowercase().contains("rm ") || text.to_lowercase().contains("format")) {
                    matched.insert("submit".to_string());
                }
            }
            AgentAction::Hotkey { keys } => {
                if let Some(hk) = is_dangerous_hotkey(keys) {
                    reasons.push(format!("Dangerous hotkey detected: {hk}"));
                    matched.insert(hk);
                }
            }
            AgentAction::Move { .. }
            | AgentAction::Scroll { .. }
            | AgentAction::Wait { .. }
            | AgentAction::SetOverlayStyle { .. } => {}
        }
    }

    if has_os_input {
        scan_text_for_risks(&response.thought, &mut matched);
        scan_text_for_risks(&response.overlay_text, &mut matched);
        for ann in &response.annotations {
            if let Some(lbl) = &ann.label {
                scan_text_for_risks(lbl, &mut matched);
            }
        }
    }

    let matched_keywords: Vec<String> = matched.into_iter().collect();
    if !matched_keywords.is_empty() && reasons.is_empty() {
        reasons.push(format!(
            "Sensitive action keyword(s) detected: {}",
            matched_keywords.join(", ")
        ));
    }

    SafetyEvaluation {
        blocked: !reasons.is_empty(),
        reasons,
        matched_keywords,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::schema::{Annotation, AnnotationType, OverlayStyle};

    fn base_response() -> AgentTurnResponse {
        AgentTurnResponse {
            thought: String::new(),
            overlay_text: String::new(),
            overlay_style: None,
            annotations: vec![],
            actions: vec![],
            requires_confirmation: false,
            confirmation_reason: None,
            done: false,
        }
    }

    #[test]
    fn test_triggers_on_risky_keywords_and_ask_confirm() {
        for kw in ["send", "delete", "remove", "pay", "purchase", "submit", "format"] {
            let mut resp = base_response();
            resp.actions.push(AgentAction::Click {
                x: 500,
                y: 500,
                button: None,
                label: Some(format!("{kw} item")),
            });
            let eval = evaluate_safety(&resp, &[]);
            assert!(eval.blocked, "keyword `{kw}` should block");
            assert!(eval.matched_keywords.contains(&kw.to_string()));
        }

        let mut ask = base_response();
        ask.actions.push(AgentAction::AskConfirm {
            message: "Siparişi onayla?".to_string(),
            reason: None,
        });
        assert!(evaluate_safety(&ask, &[]).blocked);

        let mut req = base_response();
        req.requires_confirmation = true;
        assert!(evaluate_safety(&req, &[]).blocked);
    }

    #[test]
    fn test_triggers_on_turkish_keywords_and_dangerous_hotkeys() {
        let mut tr = base_response();
        tr.actions.push(AgentAction::Click {
            x: 200,
            y: 300,
            button: None,
            label: Some("Şimdi Satın Al".to_string()),
        });
        let eval = evaluate_safety(&tr, &[]);
        assert!(eval.blocked);
        assert!(eval.matched_keywords.contains(&"satın al".to_string()));

        let mut hk = base_response();
        hk.actions.push(AgentAction::Hotkey {
            keys: vec!["Alt".to_string(), "F4".to_string()],
        });
        let hk_eval = evaluate_safety(&hk, &[]);
        assert!(hk_eval.blocked);
        assert!(hk_eval.matched_keywords.contains(&"alt+f4".to_string()));

        let mut tr_upper = base_response();
        tr_upper.actions.push(AgentAction::Click {
            x: 100,
            y: 100,
            button: None,
            label: Some("DOSYAYI SİL".to_string()),
        });
        assert!(evaluate_safety(&tr_upper, &[]).blocked);
    }

    #[test]
    fn test_triggers_when_clicking_near_sensitive_ui_element() {
        let mut resp = base_response();
        resp.actions.push(AgentAction::Click {
            x: 820,
            y: 640,
            button: None,
            label: None,
        });
        let ui = vec![UiElementSummary {
            id: 0,
            role: "Button".to_string(),
            name: "Delete Account".to_string(),
            x: 810,
            y: 635,
            w: 110,
            h: 40,
            enabled: true,
            focused: false,
        }];
        let eval = evaluate_safety(&resp, &ui);
        assert!(eval.blocked);
        assert!(eval.matched_keywords.contains(&"delete".to_string()));
    }

    #[test]
    fn test_no_false_positive_on_substrings_or_overlay_style() {
        let mut resp = base_response();
        resp.thought = "Open display information panel".to_string();
        resp.overlay_text = "Görüntü bilgisi açılıyor".to_string();
        resp.annotations.push(Annotation {
            kind: AnnotationType::Box,
            x: 300,
            y: 300,
            w: Some(120),
            h: Some(40),
            x2: None,
            y2: None,
            points: None,
            color: None,
            label: Some("Information".to_string()),
        });
        resp.actions.push(AgentAction::Click {
            x: 300,
            y: 300,
            button: None,
            label: Some("Display".to_string()),
        });
        let eval = evaluate_safety(&resp, &[]);
        assert!(
            !eval.blocked,
            "substrings like 'display'/'information' must NOT trigger pay/format: {:?}",
            eval
        );

        let mut style_only = base_response();
        style_only.thought = "User said format text larger".to_string();
        style_only.actions.push(AgentAction::SetOverlayStyle {
            style: OverlayStyle {
                font_size: Some("xl".to_string()),
                ..Default::default()
            },
        });
        assert!(!evaluate_safety(&style_only, &[]).blocked);
    }
}
