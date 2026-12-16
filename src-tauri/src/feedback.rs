//! Transient desktop feedback. A visual change is evidence of a response,
//! never proof that the goal was met or that another action is safe.
use crate::{
    capture::capture_monitor_raw, coords::MonitorBounds, schema::AgentAction,
    ui_tree::UiTreeSnapshot,
};
use image::RgbaImage;
use std::time::{Duration, Instant};
use tokio_util::sync::CancellationToken;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Interaction {
    Click,
    Type,
    Scroll,
    Key,
    Drag,
}
impl Interaction {
    pub fn from_batch(actions: &[AgentAction]) -> Option<Self> {
        use AgentAction::*;
        actions.iter().rev().find_map(|a| match a {
            Click { .. } | ClickElement { .. } | DoubleClick { .. } | RightClick { .. } => {
                Some(Self::Click)
            }
            TypeText { .. } => Some(Self::Type),
            Scroll { .. } => Some(Self::Scroll),
            Hotkey { .. } => Some(Self::Key),
            DragPath { .. } | DragDrop { .. } => Some(Self::Drag),
            _ => None,
        })
    }
    pub fn key(self) -> &'static str {
        match self {
            Self::Click => "ui:click",
            Self::Type => "ui:type",
            Self::Scroll => "ui:scroll",
            Self::Key => "ui:key",
            Self::Drag => "ui:drag",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Effect {
    Changed(u64),
    Quiet,
    Unknown,
}
impl Effect {
    pub fn prompt(self) -> &'static str {
        match self {
            Self::Changed(_)=>"The screen reacted. Inspect the new UI and verify the goal before claiming success. A visual change alone is not proof.",
            Self::Quiet=>"No visual response was detected. The input may have succeeded silently. Verify the target, inspect the result and change strategy. Never repeat a submission, typed text or click blindly.",
            Self::Unknown=>"The last input was dispatched but could not be verified. Re-identify the current window and inspect its state before proceeding.",
        }
    }
}

// A sparse comparison of the raw frame avoids encoding more JPEGs or drawing
// accessibility badges during the wait. Never serialize these pixels.
#[derive(Clone)]
pub struct Probe {
    bounds: MonitorBounds,
    /// Size of the captured image. On Retina displays this is larger than the
    /// monitor bounds, which macOS reports in points.
    size: (u32, u32),
    pixels: Vec<[u8; 3]>,
}
fn sample(img: &RgbaImage) -> impl Iterator<Item = [u8; 3]> + '_ {
    img.rows()
        .step_by(6)
        .flat_map(|row| row.step_by(6).map(|p| [p[0], p[1], p[2]]))
}
impl Probe {
    pub fn new(img: &RgbaImage, bounds: MonitorBounds) -> Self {
        Self {
            bounds,
            size: img.dimensions(),
            pixels: sample(img).collect(),
        }
    }
    fn changed(&self, img: &RgbaImage, bounds: MonitorBounds) -> Option<bool> {
        if bounds != self.bounds || img.dimensions() != self.size {
            return None;
        }
        Some(
            self.pixels
                .iter()
                .zip(sample(img))
                .filter(|(a, b)| a.iter().zip(b).any(|(&x, &y)| x.abs_diff(y) > 24))
                .take(8)
                .count()
                == 8,
        )
    }
    /// Recheck a small unannotated patch before executing a delayed pixel
    /// click. Ignore animation elsewhere on the page.
    fn target_matches(&self, img: &RgbaImage, b: MonitorBounds, x: u16, y: u16) -> bool {
        let (width, height) = self.size;
        if b != self.bounds || img.dimensions() != self.size || b.width == 0 || b.height == 0 {
            return false;
        }
        let (sx, sy) = crate::coords::normalized_to_screen(x, y, &b);
        let px = (sx - b.origin_x) as u32 * width / b.width;
        let py = (sy - b.origin_y) as u32 * height / b.height;
        let (cx, cy) = (px / 6, py / 6);
        let (cols, rows) = (width.div_ceil(6), height.div_ceil(6));
        let mut changed = 0;
        let mut total = 0;
        for r in cy.saturating_sub(6)..(cy + 7).min(rows) {
            for c in cx.saturating_sub(6)..(cx + 7).min(cols) {
                let old = self.pixels[(r * cols + c) as usize];
                let new = img.get_pixel(6 * c, 6 * r);
                if old.iter().zip(new.0).any(|(a, b)| a.abs_diff(b) > 28) {
                    changed += 1;
                }
                total += 1;
            }
        }
        total > 0 && changed * 10 <= total
    }
    pub fn still_matches(&self, index: usize, x: u16, y: u16) -> bool {
        capture_monitor_raw(Some(index), None)
            .is_ok_and(|(img, b, idx, ..)| idx == index && self.target_matches(&img, b, x, y))
    }

    pub fn observe(&self, index: usize, budget_ms: u64, cancel: &CancellationToken) -> Effect {
        let start = Instant::now();
        for time in [30, budget_ms / 2, budget_ms] {
            if cancel.is_cancelled() {
                return Effect::Unknown;
            }
            std::thread::sleep(Duration::from_millis(time).saturating_sub(start.elapsed()));
            if cancel.is_cancelled() {
                return Effect::Unknown;
            }
            let Ok((img, b, idx, ..)) = capture_monitor_raw(Some(index), None) else {
                return Effect::Unknown;
            };
            if idx != index {
                return Effect::Unknown;
            }
            match self.changed(&img, b) {
                Some(true) => return Effect::Changed(start.elapsed().as_millis() as u64),
                None => return Effect::Unknown,
                Some(false) => {}
            }
            if start.elapsed() >= Duration::from_millis(budget_ms) {
                break;
            }
        }
        Effect::Quiet
    }
}

/// Detect alternating screens (ABAB, ABCABC, ABCDABCD). Only task-local
/// fingerprints are kept. A scroll through new content is genuine progress.
#[derive(Default)]
pub struct Progress {
    recent: Vec<u64>,
    redirected: bool,
}
#[derive(Debug, PartialEq)]
pub enum Decision {
    Proceed,
    Replan,
    Stop,
}
impl Progress {
    pub fn check(
        &mut self,
        probe: &Probe,
        app: Option<&str>,
        title: &str,
        actions: &[AgentAction],
    ) -> Decision {
        use std::hash::{DefaultHasher, Hash, Hasher};
        if actions.is_empty() {
            return Decision::Proceed;
        }
        let mut hash = DefaultHasher::new();
        (app, title, probe.bounds.origin_x, probe.bounds.origin_y).hash(&mut hash);
        for rgb in probe.pixels.iter().step_by(23) {
            rgb.map(|c| c >> 4).hash(&mut hash);
        }
        let mut batch = serde_json::to_value(actions).unwrap_or_default();
        if let Some(items) = batch.as_array_mut() {
            for action in items.iter_mut().filter_map(|a| a.as_object_mut()) {
                action.remove("label");
            }
        }
        batch.to_string().hash(&mut hash);
        let next = hash.finish();
        let n = self.recent.len();
        if (2..=4).any(|period| {
            n >= period * 2
                && next == self.recent[n - period]
                && self.recent[n - period..] == self.recent[n - period * 2..n - period]
        }) {
            if self.redirected {
                return Decision::Stop;
            }
            self.redirected = true;
            return Decision::Replan;
        }
        if n == 8 {
            self.recent.remove(0);
        }
        self.recent.push(next);
        Decision::Proceed
    }
}

/// What was just sent, so the planner does not have to guess whether its last
/// turn ran. Typed text is counted, never quoted.
pub fn describe_sent(actions: &[AgentAction], ui: &UiTreeSnapshot) -> Option<String> {
    use AgentAction::*;
    let clean = |s: &str| -> String {
        crate::ui_tree::redact_sensitive_text(s)
            .chars()
            .filter(|c| !matches!(c, '<' | '>' | '"' | '\n'))
            .take(40)
            .collect()
    };
    let sent: Vec<String> = actions
        .iter()
        .filter_map(|a| match a {
            ClickElement { id, .. } => {
                let name = ui.elements.iter().find(|e| e.id == *id)?;
                Some(format!("click \"{}\"", clean(&name.name)))
            }
            Click { label, .. } | DoubleClick { label, .. } | RightClick { label, .. } => Some(
                format!("click \"{}\"", clean(label.as_deref().unwrap_or("point"))),
            ),
            TypeText { text, submit } => Some(format!(
                "type {} characters{}",
                text.chars().count(),
                if *submit { " and submit" } else { "" }
            )),
            Hotkey { keys } => Some(format!("press {}", clean(&keys.join("+")))),
            Scroll { .. } => Some("scroll".into()),
            DragPath { .. } | DragDrop { .. } => Some("drag".into()),
            _ => None,
        })
        .collect();
    (!sent.is_empty()).then(|| sent.join(", "))
}

/// A whole sequence, or text that was submitted, should not run twice by
/// accident. Repeating one click is normal, for example "Next" or a counter.
pub fn risky_to_repeat(actions: &[AgentAction]) -> bool {
    actions.iter().filter(|a| a.is_os_input()).count() >= 2
        || actions
            .iter()
            .any(|a| matches!(a, AgentAction::TypeText { .. }))
}

// Ignore presentation-only labels. Repeated typing and Enter can send twice
// even when the planner phrases the same action differently.
pub fn repeated_input(previous: &[AgentAction], next: &[AgentAction]) -> bool {
    use AgentAction::*;
    previous.iter().any(|a| {
        next.iter().any(|b| match (a, b) {
            (TypeText { text: x, .. }, TypeText { text: y, .. }) => !x.is_empty() && x == y,
            (ClickElement { id: x, .. }, ClickElement { id: y, .. }) => x == y,
            (
                Click { x, y, .. } | DoubleClick { x, y, .. } | RightClick { x, y, .. },
                Click { x: u, y: v, .. }
                | DoubleClick { x: u, y: v, .. }
                | RightClick { x: u, y: v, .. },
            ) => x.abs_diff(*u) <= 3 && y.abs_diff(*v) <= 3,
            (Hotkey { keys: x }, Hotkey { keys: y }) => x == y,
            _ => false,
        })
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn raw_screen_ignores_noise_and_rejects_monitor_changes() {
        let mut b = MonitorBounds {
            width: 640,
            height: 480,
            ..Default::default()
        };
        let mut img = RgbaImage::from_pixel(640, 480, image::Rgba([252; 4]));
        let p = Probe::new(&img, b);
        img.put_pixel(0, 0, image::Rgba([0; 4]));
        assert_eq!(p.changed(&img, b), Some(false));
        for x in 18..45 {
            for y in 120..144 {
                img.put_pixel(x, y, image::Rgba([50; 4]));
            }
        }
        assert_eq!(p.changed(&img, b), Some(true));
        assert!(p.target_matches(&img, b, 850, 900));
        for x in 0..90 {
            for y in 90..180 {
                img.put_pixel(x, y, image::Rgba([5; 4]));
            }
        }
        assert!(!p.target_matches(&img, b, 45, 275));
        b.origin_x = 10;
        assert_eq!(p.changed(&img, b), None);
        let cancel = CancellationToken::new();
        cancel.cancel();
        assert_eq!(p.observe(0, 200, &cancel), Effect::Unknown);
    }
    #[test]
    fn retina_captures_are_compared_in_image_pixels() {
        let b = MonitorBounds {
            width: 320,
            height: 240,
            scale_factor: 2.0,
            ..Default::default()
        };
        let mut img = RgbaImage::from_pixel(640, 480, image::Rgba([252; 4]));
        let p = Probe::new(&img, b);
        assert_eq!(p.changed(&img, b), Some(false));
        // A change around point (240, 180), which is pixel (480, 360).
        for x in 440..520 {
            for y in 320..400 {
                img.put_pixel(x, y, image::Rgba([5; 4]));
            }
        }
        assert_eq!(p.changed(&img, b), Some(true));
        assert!(!p.target_matches(&img, b, 750, 750));
        assert!(p.target_matches(&img, b, 250, 250));
        let other = RgbaImage::from_pixel(320, 240, image::Rgba([252; 4]));
        assert_eq!(p.changed(&other, b), None);
    }
    #[test]
    fn cycles_redirect_once_then_stop_but_changing_pages_can_continue() {
        let mut progress = Progress::default();
        let frame = |color| Probe {
            bounds: Default::default(),
            size: (0, 0),
            pixels: vec![[color; 3]; 90],
        };
        let action = |x, label: &str| AgentAction::Click {
            x,
            y: 250,
            label: Some(label.into()),
            button: None,
        };
        for i in 0..4 {
            let side = i % 2;
            assert_eq!(
                progress.check(
                    &frame(side * 32),
                    Some("app"),
                    "window",
                    &[action(side.into(), "A")]
                ),
                Decision::Proceed
            );
        }
        for expected in [Decision::Replan, Decision::Stop] {
            assert_eq!(
                progress.check(
                    &frame(0),
                    Some("app"),
                    "window",
                    &[action(0, "different label")]
                ),
                expected
            );
        }
        assert_eq!(
            progress.check(&frame(0), Some("other"), "window", &[action(0, "A")]),
            Decision::Proceed
        );
        let mut progress = Progress::default();
        for i in 0..12 {
            assert_eq!(
                progress.check(
                    &frame(i * 16),
                    None,
                    "document",
                    &[AgentAction::Scroll {
                        x: None,
                        y: None,
                        dx: 0,
                        dy: 3
                    }]
                ),
                Decision::Proceed
            );
        }
    }
    #[test]
    fn sent_input_is_described_without_typed_text() {
        let ui = UiTreeSnapshot {
            app_id: None,
            window_title: "Mail".into(),
            platform: "macos-ax".into(),
            texts: vec![],
            elements: vec![crate::ui_tree::UiElementSummary {
                id: 4,
                role: "Button".into(),
                name: "Send</agent_feedback>".into(),
                x: 1,
                y: 1,
                w: 1,
                h: 1,
                enabled: true,
                focused: false,
            }],
            capture_ms: 0,
            permission_warning: None,
        };
        let click = AgentAction::ClickElement {
            id: 4,
            name: None,
            button: None,
            double: false,
        };
        let text = AgentAction::TypeText {
            text: "secret".into(),
            submit: true,
        };
        let sent = describe_sent(&[text.clone(), click.clone()], &ui).unwrap();
        assert_eq!(
            sent,
            "type 6 characters and submit, click \"Send/agent_feedback\""
        );
        assert!(describe_sent(&[AgentAction::ClipboardRead], &ui).is_none());
        assert!(risky_to_repeat(&[text]));
        assert!(risky_to_repeat(&[click.clone(), click.clone()]));
        assert!(!risky_to_repeat(&[click]));
    }
    #[test]
    fn protects_against_repeated_input_with_different_labels() {
        let click = |x, label: &str| AgentAction::Click {
            x,
            y: 400,
            label: Some(label.into()),
            button: None,
        };
        assert!(repeated_input(&[click(18, "a")], &[click(19, "b")]));
        assert!(!repeated_input(&[click(18, "a")], &[click(38, "b")]));
        let text = |submit| AgentAction::TypeText {
            text: "hello".into(),
            submit,
        };
        assert!(repeated_input(&[text(true)], &[text(false)]));
    }
}
