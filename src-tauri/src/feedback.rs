//! Transient desktop feedback. A visual change is evidence of a response,
//! never proof that the goal was met or that another action is safe.
use crate::{capture::capture_monitor_raw, coords::MonitorBounds, schema::AgentAction};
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
pub struct Probe {
    bounds: MonitorBounds,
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
            pixels: sample(img).collect(),
        }
    }
    fn changed(&self, img: &RgbaImage, bounds: MonitorBounds) -> Option<bool> {
        if bounds != self.bounds || img.dimensions() != (bounds.width, bounds.height) {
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
        b.origin_x = 10;
        assert_eq!(p.changed(&img, b), None);
        let cancel = CancellationToken::new();
        cancel.cancel();
        assert_eq!(p.observe(0, 200, &cancel), Effect::Unknown);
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
