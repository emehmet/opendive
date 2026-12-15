use serde::{Deserialize, Deserializer, Serialize};
use thiserror::Error;

fn deserialize_norm_coord<'de, D>(deserializer: D) -> Result<u16, D::Error>
where
    D: Deserializer<'de>,
{
    let val = f64::deserialize(deserializer)?;
    if !val.is_finite() {
        return Err(serde::de::Error::custom("coordinate must be finite"));
    }
    Ok(val.clamp(0.0, 1000.0).round() as u16)
}

fn deserialize_opt_norm_coord<'de, D>(deserializer: D) -> Result<Option<u16>, D::Error>
where
    D: Deserializer<'de>,
{
    let opt = Option::<f64>::deserialize(deserializer)?;
    Ok(opt.map(|val| {
        if val.is_finite() {
            val.clamp(0.0, 1000.0).round() as u16
        } else {
            0
        }
    }))
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
pub struct OverlayStyle {
    #[serde(default)]
    pub font_size: Option<String>,
    #[serde(default)]
    pub theme: Option<String>,
    #[serde(default)]
    pub bg_color: Option<String>,
    #[serde(default)]
    pub text_color: Option<String>,
    #[serde(default)]
    pub accent_color: Option<String>,
    #[serde(default)]
    pub opacity: Option<f32>,
    #[serde(default)]
    pub position: Option<String>,
    #[serde(default)]
    pub max_width: Option<u16>,
}

impl OverlayStyle {
    pub fn default_dark() -> Self {
        Self {
            font_size: Some("md".to_string()),
            theme: Some("dark".to_string()),
            bg_color: Some("rgba(22, 22, 24, 0.90)".to_string()),
            text_color: Some("#f5f5f7".to_string()),
            accent_color: Some("#60a5fa".to_string()),
            opacity: Some(0.94),
            position: Some("bottom-center".to_string()),
            max_width: Some(580),
        }
    }

    pub fn merge(&mut self, patch: &OverlayStyle) {
        if patch.font_size.is_some() {
            self.font_size = patch.font_size.clone();
        }
        if patch.theme.is_some() {
            self.theme = patch.theme.clone();
        }
        if patch.bg_color.is_some() {
            self.bg_color = patch.bg_color.clone();
        }
        if patch.text_color.is_some() {
            self.text_color = patch.text_color.clone();
        }
        if patch.accent_color.is_some() {
            self.accent_color = patch.accent_color.clone();
        }
        if let Some(op) = patch.opacity {
            if op.is_finite() {
                self.opacity = Some(op.clamp(0.2, 1.0));
            }
        }
        if patch.position.is_some() {
            self.position = patch.position.clone();
        }
        if patch.max_width.is_some() {
            self.max_width = patch.max_width;
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct AnnotationPoint {
    #[serde(deserialize_with = "deserialize_norm_coord")]
    pub x: u16,
    #[serde(deserialize_with = "deserialize_norm_coord")]
    pub y: u16,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum AnnotationType {
    Circle,
    Arrow,
    Box,
    Freehand,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Annotation {
    #[serde(rename = "type", alias = "kind")]
    pub kind: AnnotationType,
    #[serde(default, deserialize_with = "deserialize_norm_coord")]
    pub x: u16,
    #[serde(default, deserialize_with = "deserialize_norm_coord")]
    pub y: u16,
    #[serde(default, deserialize_with = "deserialize_opt_norm_coord")]
    pub w: Option<u16>,
    #[serde(default, deserialize_with = "deserialize_opt_norm_coord")]
    pub h: Option<u16>,
    #[serde(default, deserialize_with = "deserialize_opt_norm_coord")]
    pub x2: Option<u16>,
    #[serde(default, deserialize_with = "deserialize_opt_norm_coord")]
    pub y2: Option<u16>,
    #[serde(default)]
    pub points: Option<Vec<AnnotationPoint>>,
    #[serde(default)]
    pub color: Option<String>,
    #[serde(default)]
    pub label: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum AgentAction {
    Move {
        #[serde(deserialize_with = "deserialize_norm_coord")]
        x: u16,
        #[serde(deserialize_with = "deserialize_norm_coord")]
        y: u16,
    },
    Click {
        #[serde(deserialize_with = "deserialize_norm_coord")]
        x: u16,
        #[serde(deserialize_with = "deserialize_norm_coord")]
        y: u16,
        #[serde(default)]
        button: Option<String>,
        #[serde(default)]
        label: Option<String>,
    },
    DoubleClick {
        #[serde(deserialize_with = "deserialize_norm_coord")]
        x: u16,
        #[serde(deserialize_with = "deserialize_norm_coord")]
        y: u16,
        #[serde(default)]
        label: Option<String>,
    },
    RightClick {
        #[serde(deserialize_with = "deserialize_norm_coord")]
        x: u16,
        #[serde(deserialize_with = "deserialize_norm_coord")]
        y: u16,
        #[serde(default)]
        label: Option<String>,
    },
    DragDrop {
        #[serde(deserialize_with = "deserialize_norm_coord")]
        from_x: u16,
        #[serde(deserialize_with = "deserialize_norm_coord")]
        from_y: u16,
        #[serde(deserialize_with = "deserialize_norm_coord")]
        to_x: u16,
        #[serde(deserialize_with = "deserialize_norm_coord")]
        to_y: u16,
        #[serde(default)]
        label: Option<String>,
    },
    TypeText {
        text: String,
        #[serde(default)]
        submit: bool,
    },
    Hotkey {
        keys: Vec<String>,
    },
    Scroll {
        #[serde(default, deserialize_with = "deserialize_opt_norm_coord")]
        x: Option<u16>,
        #[serde(default, deserialize_with = "deserialize_opt_norm_coord")]
        y: Option<u16>,
        #[serde(default)]
        dx: i32,
        #[serde(default)]
        dy: i32,
    },
    Wait {
        ms: u64,
    },
    OpenUrl {
        url: String,
    },
    LaunchApp {
        app: String,
    },
    SetOverlayStyle {
        style: OverlayStyle,
    },
    AskConfirm {
        #[serde(default)]
        message: String,
        #[serde(default)]
        reason: Option<String>,
    },
}

impl AgentAction {
    pub fn action_type_name(&self) -> &'static str {
        match self {
            AgentAction::Move { .. } => "move",
            AgentAction::Click { .. } => "click",
            AgentAction::DoubleClick { .. } => "double_click",
            AgentAction::RightClick { .. } => "right_click",
            AgentAction::DragDrop { .. } => "drag_drop",
            AgentAction::TypeText { .. } => "type_text",
            AgentAction::Hotkey { .. } => "hotkey",
            AgentAction::Scroll { .. } => "scroll",
            AgentAction::Wait { .. } => "wait",
            AgentAction::OpenUrl { .. } => "open_url",
            AgentAction::LaunchApp { .. } => "launch_app",
            AgentAction::SetOverlayStyle { .. } => "set_overlay_style",
            AgentAction::AskConfirm { .. } => "ask_confirm",
        }
    }

    pub fn is_os_input(&self) -> bool {
        !matches!(
            self,
            AgentAction::SetOverlayStyle { .. } | AgentAction::AskConfirm { .. }
        )
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct AgentTurnResponse {
    #[serde(default)]
    pub thought: String,
    #[serde(default)]
    pub overlay_text: String,
    #[serde(default)]
    pub overlay_style: Option<OverlayStyle>,
    #[serde(default)]
    pub annotations: Vec<Annotation>,
    #[serde(default)]
    pub actions: Vec<AgentAction>,
    #[serde(default)]
    pub requires_confirmation: bool,
    #[serde(default)]
    pub confirmation_reason: Option<String>,
    #[serde(default)]
    pub done: bool,
}

#[derive(Debug, Error)]
pub enum ParseError {
    #[error("No JSON object found in model output")]
    NoJsonFound,
    #[error("Invalid agent response JSON: {0}")]
    JsonError(#[from] serde_json::Error),
}

fn strip_markdown_fences(raw: &str) -> &str {
    let trimmed = raw.trim();
    if let Some(rest) = trimmed.strip_prefix("```json") {
        if let Some(inner) = rest.trim_start().strip_suffix("```") {
            return inner.trim();
        }
    }
    if let Some(rest) = trimmed.strip_prefix("```") {
        if let Some(inner) = rest.trim_start().strip_suffix("```") {
            return inner.trim();
        }
    }
    trimmed
}

fn extract_json_object(raw: &str) -> Option<&str> {
    let stripped = strip_markdown_fences(raw);
    let mut start_idx = None;
    let mut depth: usize = 0;
    let mut in_string = false;
    let mut escaped = false;

    for (idx, ch) in stripped.char_indices() {
        if in_string {
            if escaped {
                escaped = false;
            } else if ch == '\\' {
                escaped = true;
            } else if ch == '"' {
                in_string = false;
            }
            continue;
        }

        match ch {
            '"' => in_string = true,
            '{' => {
                if start_idx.is_none() {
                    start_idx = Some(idx);
                }
                depth += 1;
            }
            '}' => {
                if depth > 0 {
                    depth -= 1;
                    if depth == 0 {
                        if let Some(start) = start_idx {
                            return Some(&stripped[start..=idx]);
                        }
                    }
                }
            }
            _ => {}
        }
    }

    None
}

/// Parses and sanitizes the strict JSON turn payload returned by the vision/LLM model.
pub fn parse_agent_response(raw: &str) -> Result<AgentTurnResponse, ParseError> {
    let json_slice = extract_json_object(raw).ok_or(ParseError::NoJsonFound)?;
    let mut parsed: AgentTurnResponse = serde_json::from_str(json_slice)?;

    // Sanitize actions (cap sleep durations, drop empty hotkeys).
    parsed.actions = parsed
        .actions
        .into_iter()
        .filter_map(|action| match action {
            AgentAction::Wait { ms } => Some(AgentAction::Wait {
                ms: ms.min(10_000),
            }),
            AgentAction::Hotkey { keys } => {
                let cleaned: Vec<String> = keys
                    .into_iter()
                    .map(|k| k.trim().to_string())
                    .filter(|k| !k.is_empty())
                    .collect();
                if cleaned.is_empty() {
                    None
                } else {
                    Some(AgentAction::Hotkey { keys: cleaned })
                }
            }
            other => Some(other),
        })
        .collect();

    Ok(parsed)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_full_strict_schema() {
        let raw = r##"{
            "thought": "Focus search bar and type query",
            "overlay_text": "Arama çubuğuna yazıyorum...",
            "overlay_style": { "font_size": "lg", "theme": "dark" },
            "annotations": [
                { "type": "circle", "x": 500, "y": 120, "w": 60, "label": "Search" },
                { "type": "arrow", "x": 400, "y": 200, "x2": 500, "y2": 120 },
                { "type": "box", "x": 500, "y": 120, "w": 300, "h": 40 },
                { "type": "freehand", "x": 100, "y": 100, "points": [{"x": 100, "y": 100}, {"x": 150, "y": 120}] }
            ],
            "actions": [
                { "type": "move", "x": 500, "y": 120 },
                { "type": "click", "x": 500, "y": 120, "label": "Search box" },
                { "type": "double_click", "x": 510, "y": 120 },
                { "type": "right_click", "x": 520, "y": 120 },
                { "type": "drag_drop", "from_x": 100, "from_y": 200, "to_x": 300, "to_y": 400 },
                { "type": "type_text", "text": "OpenDive", "submit": true },
                { "type": "hotkey", "keys": ["ctrl", "k"] },
                { "type": "scroll", "x": 500, "y": 500, "dx": 0, "dy": -3 },
                { "type": "wait", "ms": 25000 },
                { "type": "set_overlay_style", "style": { "font_size": "xl", "bg_color": "#090d16" } },
                { "type": "ask_confirm", "message": "Devam edilsin mi?", "reason": "Test confirm" }
            ],
            "requires_confirmation": true,
            "done": false
        }"##;

        let res = parse_agent_response(raw).expect("should parse full schema");
        assert_eq!(res.annotations.len(), 4);
        assert_eq!(res.actions.len(), 11);
        assert!(res.requires_confirmation);
        assert!(!res.done);
        assert!(matches!(res.actions[8], AgentAction::Wait { ms: 10_000 }));
    }

    #[test]
    fn test_parse_markdown_wrapped_json_with_prose_and_float_clamping() {
        let raw = r#"Sure! Here is the next step:
```json
{
  "thought": "Brace { inside string } must not break extractor",
  "overlay_text": "Butonu vurguluyorum",
  "annotations": [
    { "type": "circle", "x": -15.4, "y": 1245.8, "label": "Clamped" }
  ],
  "actions": [
    { "type": "click", "x": 499.6, "y": 300.2 }
  ],
  "requires_confirmation": false,
  "done": true
}
```
Let me know if you need anything else."#;

        let res = parse_agent_response(raw).expect("should extract markdown JSON");
        assert_eq!(res.annotations[0].x, 0);
        assert_eq!(res.annotations[0].y, 1000);
        assert!(matches!(
            res.actions[0],
            AgentAction::Click { x: 500, y: 300, .. }
        ));
        assert!(res.done);
    }

    #[test]
    fn test_overlay_style_merge() {
        let mut style = OverlayStyle::default_dark();
        let patch = OverlayStyle {
            font_size: Some("xl".to_string()),
            theme: Some("high-contrast".to_string()),
            opacity: Some(1.5),
            ..Default::default()
        };
        style.merge(&patch);
        assert_eq!(style.font_size.as_deref(), Some("xl"));
        assert_eq!(style.theme.as_deref(), Some("high-contrast"));
        assert_eq!(style.opacity, Some(1.0));
        assert_eq!(style.position.as_deref(), Some("bottom-center"));
    }

    #[test]
    fn test_parse_invalid_json_returns_error() {
        assert!(matches!(
            parse_agent_response("plain text without json"),
            Err(ParseError::NoJsonFound)
        ));
        assert!(matches!(
            parse_agent_response("{ broken json }"),
            Err(ParseError::JsonError(_))
        ));
    }

    #[test]
    fn test_parse_open_url_action() {
        let raw = r#"{
            "thought": "Open YouTube directly",
            "overlay_text": "YouTube açılıyor...",
            "annotations": [],
            "actions": [
                { "type": "open_url", "url": "https://www.youtube.com" }
            ],
            "requires_confirmation": false,
            "done": true
        }"#;
        let res = parse_agent_response(raw).expect("open_url parses");
        assert_eq!(res.actions.len(), 1);
        assert!(matches!(
            &res.actions[0],
            AgentAction::OpenUrl { url } if url == "https://www.youtube.com"
        ));
        assert!(res.done);
    }

    #[test]
    fn test_parse_launch_app_action() {
        let raw = r#"{
            "thought": "Open Paint directly",
            "overlay_text": "Paint açılıyor...",
            "annotations": [],
            "actions": [
                { "type": "launch_app", "app": "paint" }
            ],
            "requires_confirmation": false,
            "done": true
        }"#;
        let res = parse_agent_response(raw).expect("launch_app parses");
        assert_eq!(res.actions.len(), 1);
        assert!(matches!(
            &res.actions[0],
            AgentAction::LaunchApp { app } if app == "paint"
        ));
        assert!(res.done);
    }
}
