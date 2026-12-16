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

/// A click given by name only, before the name is matched to a control.
pub const UNRESOLVED_ELEMENT: usize = usize::MAX;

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
    DragPath {
        points: Vec<AnnotationPoint>,
        #[serde(default)]
        label: Option<String>,
    },
    DrawClock {
        x: u16,
        y: u16,
        radius: u16,
        hour: u8,
        minute: u8,
    },
    ClickElement {
        id: usize,
        /// The control name the model says it is clicking, checked against `id`.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        name: Option<String>,
        #[serde(default)]
        button: Option<String>,
        #[serde(default)]
        double: bool,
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
    SwitchMonitor {
        monitor: usize,
    },
    FocusWindow {
        title: String,
    },
    ManageWindow {
        #[serde(default)]
        title: Option<String>,
        op: String,
        #[serde(default)]
        monitor: Option<usize>,
    },
    RunShell {
        command: String,
        #[serde(default)]
        timeout_ms: Option<u64>,
    },
    SystemQuery {
        kind: String,
        #[serde(default)]
        arg: Option<String>,
    },
    SystemControl {
        command: String,
        #[serde(default)]
        value: Option<i32>,
    },
    ClipboardRead,
    ClipboardWrite {
        text: String,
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
            AgentAction::DrawClock { .. } => "draw_clock",
            AgentAction::Move { .. } => "move",
            AgentAction::Click { .. } => "click",
            AgentAction::DoubleClick { .. } => "double_click",
            AgentAction::RightClick { .. } => "right_click",
            AgentAction::DragDrop { .. } => "drag_drop",
            AgentAction::DragPath { .. } => "drag_path",
            AgentAction::ClickElement { .. } => "click_element",
            AgentAction::TypeText { .. } => "type_text",
            AgentAction::Hotkey { .. } => "hotkey",
            AgentAction::Scroll { .. } => "scroll",
            AgentAction::Wait { .. } => "wait",
            AgentAction::OpenUrl { .. } => "open_url",
            AgentAction::LaunchApp { .. } => "launch_app",
            AgentAction::SwitchMonitor { .. } => "switch_monitor",
            AgentAction::FocusWindow { .. } => "focus_window",
            AgentAction::ManageWindow { .. } => "manage_window",
            AgentAction::RunShell { .. } => "run_shell",
            AgentAction::SystemQuery { .. } => "system_query",
            AgentAction::SystemControl { .. } => "system_control",
            AgentAction::ClipboardRead => "clipboard_read",
            AgentAction::ClipboardWrite { .. } => "clipboard_write",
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
    #[error("Empty, invalid or oversized action plan")]
    InvalidPlan,
    #[error("No JSON object found in model output")]
    NoJsonFound,
    #[error("Invalid agent response JSON: {0}")]
    JsonError(#[from] serde_json::Error),
}

fn strip_markdown_fences(raw: &str) -> &str {
    let trimmed = raw.trim();
    if let Some(rest) = trimmed.strip_prefix("```json") {
        let body = rest.trim_start();
        if let Some(inner) = body.strip_suffix("```") {
            return inner.trim();
        }
        return body;
    }
    if let Some(rest) = trimmed.strip_prefix("```") {
        let body = rest.trim_start();
        if let Some(inner) = body.strip_suffix("```") {
            return inner.trim();
        }
        return body;
    }
    trimmed
}

fn extract_balanced_json_object(stripped: &str) -> Option<&str> {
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
            '}' if depth > 0 => {
                depth -= 1;
                if depth == 0 {
                    if let Some(start) = start_idx {
                        return Some(&stripped[start..=idx]);
                    }
                }
            }
            _ => {}
        }
    }

    None
}

fn get_any<'a>(
    map: &'a serde_json::Map<String, serde_json::Value>,
    keys: &[&str],
) -> Option<&'a serde_json::Value> {
    for &k in keys {
        if let Some(v) = map.get(k) {
            if !v.is_null() {
                return Some(v);
            }
        }
    }
    None
}

fn as_norm_coord(v: &serde_json::Value) -> Option<u16> {
    let f = match v {
        serde_json::Value::Number(n) => n.as_f64()?,
        serde_json::Value::String(s) => s.trim().parse::<f64>().ok()?,
        _ => return None,
    };
    if !f.is_finite() {
        return None;
    }
    Some(f.clamp(0.0, 1000.0).round() as u16)
}

fn as_i32_rounded(v: &serde_json::Value) -> Option<i32> {
    match v {
        serde_json::Value::Number(n) => {
            n.as_i64().and_then(|x| i32::try_from(x).ok()).or_else(|| {
                n.as_f64()
                    .filter(|f| f.is_finite())
                    .map(|f| f.round() as i32)
            })
        }
        serde_json::Value::String(s) => s
            .trim()
            .parse::<f64>()
            .ok()
            .filter(|f| f.is_finite())
            .map(|f| f.round() as i32),
        _ => None,
    }
}

fn as_u64_rounded(v: &serde_json::Value) -> Option<u64> {
    match v {
        serde_json::Value::Number(n) => n.as_u64().or_else(|| {
            n.as_f64()
                .filter(|f| f.is_finite() && *f >= 0.0)
                .map(|f| f.round() as u64)
        }),
        serde_json::Value::String(s) => s
            .trim()
            .parse::<f64>()
            .ok()
            .filter(|f| f.is_finite() && *f >= 0.0)
            .map(|f| f.round() as u64),
        _ => None,
    }
}

fn parse_point_value(v: &serde_json::Value) -> Option<AnnotationPoint> {
    match v {
        serde_json::Value::Object(obj) => {
            let x = get_any(obj, &["x", "x1"]).and_then(as_norm_coord)?;
            let y = get_any(obj, &["y", "y1"]).and_then(as_norm_coord)?;
            Some(AnnotationPoint { x, y })
        }
        serde_json::Value::Array(arr) if arr.len() >= 2 => {
            let x = as_norm_coord(&arr[0])?;
            let y = as_norm_coord(&arr[1])?;
            Some(AnnotationPoint { x, y })
        }
        _ => None,
    }
}

fn parse_annotation_value(v: &serde_json::Value) -> Option<Annotation> {
    let obj = v.as_object()?;
    let raw_kind = get_any(obj, &["type", "kind"])?
        .as_str()?
        .trim()
        .to_ascii_lowercase();
    let kind = match raw_kind.as_str() {
        "circle" | "oval" | "ellipse" | "dot" => AnnotationType::Circle,
        "arrow" | "pointer" => AnnotationType::Arrow,
        "box" | "rect" | "rectangle" | "square" => AnnotationType::Box,
        "freehand" | "line" | "path" | "stroke" | "polyline" => AnnotationType::Freehand,
        _ => return None,
    };

    let x = get_any(obj, &["x", "x1", "from_x"])
        .and_then(as_norm_coord)
        .unwrap_or(0);
    let y = get_any(obj, &["y", "y1", "from_y"])
        .and_then(as_norm_coord)
        .unwrap_or(0);
    let w = get_any(obj, &["w", "width"]).and_then(as_norm_coord);
    let h = get_any(obj, &["h", "height"]).and_then(as_norm_coord);
    let x2 = get_any(obj, &["x2", "to_x"]).and_then(as_norm_coord);
    let y2 = get_any(obj, &["y2", "to_y"]).and_then(as_norm_coord);
    let points = get_any(obj, &["points", "path"])
        .and_then(|pv| pv.as_array())
        .map(|arr| arr.iter().filter_map(parse_point_value).collect::<Vec<_>>())
        .filter(|pts| !pts.is_empty());
    let color = get_any(obj, &["color", "stroke"])
        .and_then(|s| s.as_str())
        .map(|s| s.to_string());
    let label = get_any(obj, &["label", "text"])
        .and_then(|s| s.as_str())
        .map(|s| s.to_string());

    Some(Annotation {
        kind,
        x,
        y,
        w,
        h,
        x2,
        y2,
        points,
        color,
        label,
    })
}

fn normalize_hotkey_tokens(v: &serde_json::Value) -> Vec<String> {
    let mut keys = Vec::new();
    match v {
        serde_json::Value::Array(arr) => {
            for item in arr {
                if let Some(s) = item.as_str() {
                    if s.contains('+') && s.trim().len() > 1 {
                        for part in s.split('+') {
                            let p = part.trim();
                            if !p.is_empty() {
                                keys.push(p.to_string());
                            }
                        }
                    } else {
                        let t = s.trim();
                        if !t.is_empty() {
                            keys.push(t.to_string());
                        }
                    }
                }
            }
        }
        serde_json::Value::String(s) => {
            for part in s.split('+') {
                let p = part.trim();
                if !p.is_empty() {
                    keys.push(p.to_string());
                }
            }
        }
        _ => {}
    }
    keys
}

fn parse_action_value(v: &serde_json::Value, out: &mut Vec<AgentAction>) {
    let Some(obj) = v.as_object() else {
        return;
    };
    let Some(raw_type) = get_any(obj, &["type", "action", "kind"]).and_then(|t| t.as_str()) else {
        return;
    };
    let kind = raw_type.trim().to_ascii_lowercase();

    match kind.as_str() {
        "draw_clock" => {
            if let Ok(clock @ AgentAction::DrawClock { .. }) = serde_json::from_value(v.clone()) {
                out.push(clock)
            }
        }
        "move" | "mouse_move" | "hover" => {
            if let (Some(x), Some(y)) = (
                get_any(obj, &["x"]).and_then(as_norm_coord),
                get_any(obj, &["y"]).and_then(as_norm_coord),
            ) {
                out.push(AgentAction::Move { x, y });
            }
        }
        "click" | "left_click" | "tap" => {
            if let (Some(x), Some(y)) = (
                get_any(obj, &["x"]).and_then(as_norm_coord),
                get_any(obj, &["y"]).and_then(as_norm_coord),
            ) {
                let button = get_any(obj, &["button"])
                    .and_then(|s| s.as_str())
                    .map(|s| s.to_string());
                let label = get_any(obj, &["label"])
                    .and_then(|s| s.as_str())
                    .map(|s| s.to_string());
                out.push(AgentAction::Click {
                    x,
                    y,
                    button,
                    label,
                });
            }
        }
        "double_click" | "dblclick" => {
            if let (Some(x), Some(y)) = (
                get_any(obj, &["x"]).and_then(as_norm_coord),
                get_any(obj, &["y"]).and_then(as_norm_coord),
            ) {
                let label = get_any(obj, &["label"])
                    .and_then(|s| s.as_str())
                    .map(|s| s.to_string());
                out.push(AgentAction::DoubleClick { x, y, label });
            }
        }
        "right_click" | "context_click" => {
            if let (Some(x), Some(y)) = (
                get_any(obj, &["x"]).and_then(as_norm_coord),
                get_any(obj, &["y"]).and_then(as_norm_coord),
            ) {
                let label = get_any(obj, &["label"])
                    .and_then(|s| s.as_str())
                    .map(|s| s.to_string());
                out.push(AgentAction::RightClick { x, y, label });
            }
        }
        "drag_drop" | "drag" | "draw" | "draw_line" | "line" | "stroke" | "swipe" => {
            let label = get_any(obj, &["label"])
                .and_then(|s| s.as_str())
                .map(|s| s.to_string());
            if let Some(pts_arr) = get_any(obj, &["points", "path"]).and_then(|p| p.as_array()) {
                let pts: Vec<AnnotationPoint> =
                    pts_arr.iter().filter_map(parse_point_value).collect();
                if pts.len() >= 2 {
                    for seg in pts.windows(2) {
                        out.push(AgentAction::DragDrop {
                            from_x: seg[0].x,
                            from_y: seg[0].y,
                            to_x: seg[1].x,
                            to_y: seg[1].y,
                            label: label.clone(),
                        });
                    }
                    return;
                }
            }
            if let (Some(from_x), Some(from_y), Some(to_x), Some(to_y)) = (
                get_any(obj, &["from_x", "start_x", "x1", "x"]).and_then(as_norm_coord),
                get_any(obj, &["from_y", "start_y", "y1", "y"]).and_then(as_norm_coord),
                get_any(obj, &["to_x", "end_x", "x2"]).and_then(as_norm_coord),
                get_any(obj, &["to_y", "end_y", "y2"]).and_then(as_norm_coord),
            ) {
                out.push(AgentAction::DragDrop {
                    from_x,
                    from_y,
                    to_x,
                    to_y,
                    label,
                });
            }
        }
        "type_text" | "type" | "write" | "input_text" => {
            if let Some(text) = get_any(obj, &["text", "value", "content"]).and_then(|s| s.as_str())
            {
                let submit = get_any(obj, &["submit", "press_enter", "enter"])
                    .and_then(|b| b.as_bool())
                    .unwrap_or(false);
                out.push(AgentAction::TypeText {
                    text: text.to_string(),
                    submit,
                });
            }
        }
        "hotkey" | "key" | "press_key" | "shortcut" => {
            if let Some(kv) = get_any(obj, &["keys", "key", "shortcut"]) {
                let keys = normalize_hotkey_tokens(kv);
                if !keys.is_empty() {
                    out.push(AgentAction::Hotkey { keys });
                }
            }
        }
        "scroll" | "wheel" => {
            let x = get_any(obj, &["x"]).and_then(as_norm_coord);
            let y = get_any(obj, &["y"]).and_then(as_norm_coord);
            let dx = get_any(obj, &["dx", "delta_x"])
                .and_then(as_i32_rounded)
                .unwrap_or(0);
            let dy = get_any(obj, &["dy", "delta_y", "amount"])
                .and_then(as_i32_rounded)
                .unwrap_or(0);
            out.push(AgentAction::Scroll { x, y, dx, dy });
        }
        "wait" | "sleep" | "delay" => {
            let ms = get_any(obj, &["ms", "duration_ms", "duration"])
                .and_then(as_u64_rounded)
                .or_else(|| {
                    get_any(obj, &["seconds", "sec"]).and_then(|s| match s {
                        serde_json::Value::Number(n) => n
                            .as_f64()
                            .filter(|f| f.is_finite() && *f >= 0.0)
                            .map(|f| (f * 1000.0).round() as u64),
                        serde_json::Value::String(st) => st
                            .trim()
                            .parse::<f64>()
                            .ok()
                            .filter(|f| f.is_finite() && *f >= 0.0)
                            .map(|f| (f * 1000.0).round() as u64),
                        _ => None,
                    })
                })
                .unwrap_or(250)
                .min(10_000);
            out.push(AgentAction::Wait { ms });
        }
        "open_url" | "navigate" | "goto" => {
            if let Some(url) = get_any(obj, &["url", "href", "link"]).and_then(|s| s.as_str()) {
                let trimmed = url.trim();
                if !trimmed.is_empty() {
                    out.push(AgentAction::OpenUrl {
                        url: trimmed.to_string(),
                    });
                }
            }
        }
        "launch_app" | "open_app" | "run_app" | "start_app" => {
            if let Some(app) = get_any(obj, &["app", "name", "target"]).and_then(|s| s.as_str()) {
                let trimmed = app.trim();
                if !trimmed.is_empty() {
                    out.push(AgentAction::LaunchApp {
                        app: trimmed.to_string(),
                    });
                }
            }
        }
        "drag_path" | "draw_path" | "polyline" | "freehand_draw" => {
            let label = get_any(obj, &["label"])
                .and_then(|s| s.as_str())
                .map(|s| s.to_string());
            if let Some(pts_arr) = get_any(obj, &["points", "path"]).and_then(|p| p.as_array()) {
                let points: Vec<AnnotationPoint> =
                    pts_arr.iter().filter_map(parse_point_value).collect();
                if points.len() >= 2 {
                    out.push(AgentAction::DragPath { points, label });
                }
            }
        }
        "click_element" | "click_id" | "tap_element" => {
            let name = get_any(obj, &["name", "label"])
                .and_then(|s| s.as_str())
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty());
            let id = get_any(obj, &["id", "element_id", "index"])
                .and_then(as_u64_rounded)
                .map(|id| id as usize)
                .or_else(|| name.is_some().then_some(UNRESOLVED_ELEMENT));
            if let Some(id) = id {
                let button = get_any(obj, &["button"])
                    .and_then(|s| s.as_str())
                    .map(|s| s.to_string());
                let double = get_any(obj, &["double", "double_click"])
                    .and_then(|b| b.as_bool())
                    .unwrap_or(false);
                out.push(AgentAction::ClickElement {
                    id,
                    name,
                    button,
                    double,
                });
            }
        }
        "switch_monitor" | "select_monitor" | "use_monitor" => {
            if let Some(monitor) =
                get_any(obj, &["monitor", "index", "monitor_index", "id"]).and_then(as_u64_rounded)
            {
                out.push(AgentAction::SwitchMonitor {
                    monitor: monitor as usize,
                });
            }
        }
        "focus_window" | "switch_window" | "activate_window" => {
            if let Some(title) =
                get_any(obj, &["title", "window", "app", "name", "query"]).and_then(|s| s.as_str())
            {
                let trimmed = title.trim();
                if !trimmed.is_empty() {
                    out.push(AgentAction::FocusWindow {
                        title: trimmed.to_string(),
                    });
                }
            }
        }
        "manage_window" | "window_control" => {
            if let Some(op) = get_any(obj, &["op", "operation", "command"]).and_then(|s| s.as_str())
            {
                let trimmed_op = op.trim();
                if !trimmed_op.is_empty() {
                    let title = get_any(obj, &["title", "window", "app"])
                        .and_then(|s| s.as_str())
                        .map(|s| s.trim().to_string())
                        .filter(|s| !s.is_empty());
                    let monitor = get_any(obj, &["monitor", "target_monitor"])
                        .and_then(as_u64_rounded)
                        .map(|m| m as usize);
                    out.push(AgentAction::ManageWindow {
                        title,
                        op: trimmed_op.to_string(),
                        monitor,
                    });
                }
            }
        }
        "run_shell" | "shell" | "powershell" | "bash" | "exec" | "run_command" => {
            if let Some(command) =
                get_any(obj, &["command", "cmd", "script"]).and_then(|s| s.as_str())
            {
                let trimmed = command.trim();
                if !trimmed.is_empty() {
                    let timeout_ms =
                        get_any(obj, &["timeout_ms", "timeout"]).and_then(as_u64_rounded);
                    out.push(AgentAction::RunShell {
                        command: trimmed.to_string(),
                        timeout_ms,
                    });
                }
            }
        }
        "system_query" | "query_system" | "os_query" => {
            if let Some(kind) = get_any(obj, &["kind", "query", "target"]).and_then(|s| s.as_str())
            {
                let trimmed = kind.trim();
                if !trimmed.is_empty() {
                    let arg = get_any(obj, &["arg", "path", "pattern", "filter"])
                        .and_then(|s| s.as_str())
                        .map(|s| s.trim().to_string())
                        .filter(|s| !s.is_empty());
                    out.push(AgentAction::SystemQuery {
                        kind: trimmed.to_string(),
                        arg,
                    });
                }
            }
        }
        "system_control" | "media_control" => {
            if let Some(command) = get_any(obj, &["command", "op"]).and_then(|s| s.as_str()) {
                let trimmed = command.trim();
                if !trimmed.is_empty() {
                    let value = get_any(obj, &["value", "level"]).and_then(as_i32_rounded);
                    out.push(AgentAction::SystemControl {
                        command: trimmed.to_string(),
                        value,
                    });
                }
            }
        }
        "clipboard_read" | "get_clipboard" | "read_clipboard" => {
            out.push(AgentAction::ClipboardRead);
        }
        "clipboard_write" | "set_clipboard" | "copy_text" => {
            if let Some(text) = get_any(obj, &["text", "value", "content"]).and_then(|s| s.as_str())
            {
                out.push(AgentAction::ClipboardWrite {
                    text: text.to_string(),
                });
            }
        }
        "set_overlay_style" => {
            if let Some(style_val) = obj.get("style").filter(|v| !v.is_null()) {
                if let Ok(style) = serde_json::from_value::<OverlayStyle>(style_val.clone()) {
                    out.push(AgentAction::SetOverlayStyle { style });
                }
            }
        }
        "ask_confirm" => {
            let message = obj
                .get("message")
                .and_then(|s| s.as_str())
                .unwrap_or("")
                .to_string();
            let reason = obj
                .get("reason")
                .and_then(|s| s.as_str())
                .map(|s| s.to_string());
            out.push(AgentAction::AskConfirm { message, reason });
        }
        other => {
            tracing::debug!("Skipping unsupported model action `{other}`");
        }
    }
}

/// Never dispatch a partial action plan.
pub fn parse_agent_response(raw: &str) -> Result<AgentTurnResponse, ParseError> {
    let json_slice =
        extract_balanced_json_object(strip_markdown_fences(raw)).ok_or(ParseError::NoJsonFound)?;
    let val: serde_json::Value = serde_json::from_str(json_slice)?;
    let Some(obj) = val.as_object() else {
        // Trigger standard JsonError via serde_json when top-level JSON is not an object.
        return Ok(serde_json::from_str::<AgentTurnResponse>(json_slice)?);
    };

    let thought = obj
        .get("thought")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    let overlay_text = obj
        .get("overlay_text")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    let overlay_style = obj
        .get("overlay_style")
        .filter(|v| !v.is_null())
        .and_then(|v| serde_json::from_value::<OverlayStyle>(v.clone()).ok());
    let annotations = obj
        .get("annotations")
        .and_then(|v| v.as_array())
        .map(|arr| {
            arr.iter()
                .filter_map(parse_annotation_value)
                .collect::<Vec<_>>()
        })
        .unwrap_or_default();
    let mut actions = Vec::new();
    if let Some(arr) = obj.get("actions").and_then(|v| v.as_array()) {
        for item in arr {
            let len = actions.len();
            parse_action_value(item, &mut actions);
            if actions.len() == len || actions.len() > 8 {
                return Err(ParseError::InvalidPlan);
            }
        }
    }
    let requires_confirmation = obj
        .get("requires_confirmation")
        .and_then(|v| v.as_bool())
        .unwrap_or(false);
    let confirmation_reason = obj
        .get("confirmation_reason")
        .and_then(|v| v.as_str())
        .filter(|s| !s.trim().is_empty())
        .map(|s| s.to_string());
    let done = obj.get("done").and_then(|v| v.as_bool()).unwrap_or(false);

    if obj
        .get("actions")
        .is_some_and(|v| !v.is_array() && !v.is_null())
        || (actions.is_empty()
            && annotations.is_empty()
            && overlay_style.is_none()
            && overlay_text.trim().is_empty())
        || obj
            .get("requires_confirmation")
            .is_some_and(|v| !v.is_boolean() && !v.is_null())
    {
        return Err(ParseError::InvalidPlan);
    }
    Ok(AgentTurnResponse {
        thought,
        overlay_text,
        overlay_style,
        annotations,
        actions,
        requires_confirmation,
        confirmation_reason,
        done,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_a_single_clock_and_rejects_an_incomplete_batch() {
        let plan=parse_agent_response(r#"{"actions":[{"type":"draw_clock","x":500,"y":500,"radius":150,"hour":10,"minute":10}]}"#).unwrap();
        assert!(matches!(
            plan.actions.as_slice(),
            [AgentAction::DrawClock { hour: 10, .. }]
        ));
        assert!(parse_agent_response(
            r#"{"actions":[{"type":"click_element"},{"type":"type_text","text":"oops"}]}"#
        )
        .is_err());
    }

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

        assert!(matches!(
            parse_agent_response(raw),
            Err(ParseError::InvalidPlan)
        ));
        let mut v: serde_json::Value = serde_json::from_str(raw).unwrap();
        let tail = v["actions"].as_array_mut().unwrap().split_off(8);
        let mut res = parse_agent_response(&v.to_string()).unwrap();
        v["actions"] = serde_json::Value::Array(tail);
        res.actions
            .extend(parse_agent_response(&v.to_string()).unwrap().actions);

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

    #[test]
    fn test_parse_paint_drag_aliases_nulls_and_line_annotations() {
        let raw = r#"{
            "thought": null,
            "overlay_text": "Paint'te kare çiziyorum.",
            "overlay_style": null,
            "annotations": [
                { "type": "line", "x1": 200, "y1": 200, "x2": 500, "y2": 200 },
                { "type": "rect", "x": 350, "y": 350, "w": 300, "h": 300 }
            ],
            "actions": [
                { "type": "drag", "x1": 200, "y1": 200, "x2": 500, "y2": 200 },
                { "type": "drag_drop", "start_x": 500, "start_y": 200, "end_x": 500, "end_y": 500 },
                { "type": "draw_line", "points": [{"x": 500, "y": 500}, {"x": 200, "y": 500}, {"x": 200, "y": 200}] },
                { "type": "hotkey", "keys": "ctrl+z" },
                { "type": "wait", "ms": 150.5 },
                { "type": "scroll", "dx": 0.0, "dy": -3.2 }
            ],
            "requires_confirmation": null,
            "confirmation_reason": null,
            "done": true
        }"#;

        let res = parse_agent_response(raw).expect("Paint aliases and nulls must parse cleanly");
        assert_eq!(res.thought, "");
        assert!(!res.requires_confirmation);
        assert!(res.done);
        assert_eq!(res.annotations.len(), 2);
        assert_eq!(res.annotations[0].kind, AnnotationType::Freehand);
        assert_eq!(res.annotations[1].kind, AnnotationType::Box);
        // 1 drag + 1 drag_drop + 2 segments from 3-point draw_line + hotkey + wait + scroll = 7
        assert_eq!(res.actions.len(), 7);
        assert!(matches!(
            res.actions[0],
            AgentAction::DragDrop {
                from_x: 200,
                from_y: 200,
                to_x: 500,
                to_y: 200,
                ..
            }
        ));
        assert!(matches!(
            res.actions[1],
            AgentAction::DragDrop {
                from_x: 500,
                from_y: 200,
                to_x: 500,
                to_y: 500,
                ..
            }
        ));
        assert!(matches!(
            &res.actions[4],
            AgentAction::Hotkey { keys } if keys == &vec!["ctrl".to_string(), "z".to_string()]
        ));
        assert!(matches!(res.actions[5], AgentAction::Wait { ms: 151 }));
        assert!(matches!(
            res.actions[6],
            AgentAction::Scroll { dx: 0, dy: -3, .. }
        ));
    }

    #[test]
    fn test_rejects_truncated_paint_json() {
        let truncated = r#"```json
{
  "thought": "Draw house in Paint",
  "overlay_text": "Ev çiziliyor...",
  "annotations": [],
  "actions": [
    { "type": "drag_drop", "from_x": 300, "from_y": 400, "to_x": 600, "to_y": 400 },
    { "type": "drag_drop", "from_x": 600, "from_y": 400, "to_x": 600, "to_y": 700 },
    { "type": "drag_drop", "from_x": 600, "from_y": 7"#;

        assert!(parse_agent_response(truncated).is_err());
        assert!(parse_agent_response(
            r#"{"actions":[{"type":"click"},{"type":"type_text","text":"example"}]}"#
        )
        .is_err());
        assert!(parse_agent_response("{}").is_err());
        let nine = [r#"{"type":"wait","ms":1}"#; 9].join(",");
        assert!(parse_agent_response(&format!(r#"{{"actions":[{nine}]}}"#)).is_err());
    }

    #[test]
    fn test_parse_computer_use_and_window_actions() {
        let raw = r#"{
            "thought": "Query installed apps and draw smooth path",
            "overlay_text": "Kontrol ediliyor...",
            "actions": [
                { "type": "click_element", "id": 14, "button": "left", "double": true },
                { "type": "drag_path", "points": [[300, 300], [400, 250], [500, 300], [400, 350]] },
                { "type": "switch_monitor", "monitor": 2 },
                { "type": "focus_window", "title": "Google Chrome" },
                { "type": "manage_window", "title": "Paint", "op": "maximize", "monitor": 1 },
                { "type": "run_shell", "command": "Get-Process | Select -First 5", "timeout_ms": 5000 },
                { "type": "system_query", "kind": "installed_apps" },
                { "type": "system_control", "command": "volume_set", "value": 45 },
                { "type": "clipboard_read" },
                { "type": "clipboard_write", "text": "Merhaba OpenDive" }
            ],
            "done": false
        }"#;

        assert!(matches!(
            parse_agent_response(raw),
            Err(ParseError::InvalidPlan)
        ));
        let mut v: serde_json::Value = serde_json::from_str(raw).unwrap();
        let tail = v["actions"].as_array_mut().unwrap().split_off(8);
        let mut res = parse_agent_response(&v.to_string()).unwrap();
        v["actions"] = serde_json::Value::Array(tail);
        res.actions
            .extend(parse_agent_response(&v.to_string()).unwrap().actions);

        assert_eq!(res.actions.len(), 10);
        assert!(matches!(
            res.actions[0],
            AgentAction::ClickElement {
                id: 14,
                double: true,
                ..
            }
        ));
        assert!(matches!(
            &res.actions[1],
            AgentAction::DragPath { points, .. } if points.len() == 4
        ));
        assert!(matches!(
            res.actions[2],
            AgentAction::SwitchMonitor { monitor: 2 }
        ));
        assert!(matches!(
            &res.actions[3],
            AgentAction::FocusWindow { title } if title == "Google Chrome"
        ));
        assert!(matches!(
            &res.actions[4],
            AgentAction::ManageWindow { op, monitor: Some(1), .. } if op == "maximize"
        ));
        assert!(matches!(
            &res.actions[5],
            AgentAction::RunShell {
                timeout_ms: Some(5000),
                ..
            }
        ));
        assert!(matches!(
            &res.actions[6],
            AgentAction::SystemQuery { kind, .. } if kind == "installed_apps"
        ));
        assert!(matches!(
            &res.actions[7],
            AgentAction::SystemControl { command, value: Some(45) } if command == "volume_set"
        ));
        assert!(matches!(res.actions[8], AgentAction::ClipboardRead));
        assert!(matches!(
            &res.actions[9],
            AgentAction::ClipboardWrite { text } if text == "Merhaba OpenDive"
        ));
    }
}
