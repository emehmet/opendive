//! Generate a numbered face in screen space, without shell scripts or temporary files.
use crate::schema::{AgentAction, AnnotationPoint};
use std::f64::consts::TAU;

// Pen paths on a three by five grid, with a separate crossbar for 4.
const DIGITS: &[&[&[u8]]] = &[
    &[&[0, 2, 14, 12, 0]],
    &[&[3, 1, 13]],
    &[&[0, 2, 8, 6, 12, 14]],
    &[&[0, 2, 8, 6, 8, 14, 12]],
    &[&[0, 6, 8], &[2, 14]],
    &[&[2, 0, 6, 8, 14, 12]],
    &[&[2, 0, 12, 14, 8, 6]],
    &[&[0, 2, 12]],
    &[&[6, 0, 2, 14, 12, 6, 8]],
    &[&[8, 6, 0, 2, 14, 12]],
];

pub fn paths(
    x: u16,
    y: u16,
    radius: u16,
    hour: u8,
    minute: u8,
    aspect: f64,
) -> Result<Vec<AgentAction>, String> {
    let r = f64::from(radius);
    let (cx, cy) = (f64::from(x), f64::from(y));
    if hour > 23
        || minute > 59
        || r < 60.
        || !aspect.is_finite()
        || aspect <= 0.
        || cx - r < 0.
        || cx + r > 1000.
        || cy - r * aspect < 0.
        || cy + r * aspect > 1000.
    {
        return Err("Clock would exceed drawing bounds or has invalid time".into());
    }
    let point = |a: f64, b: f64| AnnotationPoint {
        x: (cx + r * a).round() as u16,
        y: (cy + r * aspect * b).round() as u16,
    };
    let radial = |turn: f64, len: f64| ((turn * TAU).sin() * len, -(turn * TAU).cos() * len);
    let mut out = vec![];
    let mut stroke = |points: Vec<AnnotationPoint>, label: String| {
        out.push(AgentAction::DragPath {
            points,
            label: Some(label),
        })
    };
    stroke(
        (0..=96)
            .map(|i| {
                let (a, b) = radial(i as f64 / 96., 1.);
                point(a, b)
            })
            .collect(),
        "face".into(),
    );
    for n in 1..=12 {
        let (a, b) = radial(n as f64 / 12., 0.81);
        let digits = n.to_string();
        for (index, digit) in digits.bytes().enumerate() {
            let offset = (index as f64 - (digits.len() - 1) as f64 / 2.) * 0.103;
            for path in DIGITS[(digit - b'0') as usize] {
                stroke(
                    path.iter()
                        .map(|p| {
                            point(
                                a + offset + (f64::from(p % 3) - 1.) * 0.035,
                                b + (f64::from(p / 3) - 2.) * 0.035,
                            )
                        })
                        .collect(),
                    digits.clone(),
                );
            }
        }
    }
    for (turn, len, label) in [
        (
            (f64::from(hour % 12) + f64::from(minute) / 60.) / 12.,
            0.47,
            "hour",
        ),
        (f64::from(minute) / 60., 0.68, "minute"),
    ] {
        let (a, b) = radial(turn, len);
        stroke(vec![point(0., 0.), point(a, b)], label.into())
    }
    Ok(out)
}

pub fn fits_window(
    strokes: &[AgentAction],
    bounds: &crate::coords::MonitorBounds,
    window: &crate::platform_win::WindowInfo,
) -> bool {
    !window.minimized
        && strokes.iter().all(|stroke| {
            let AgentAction::DragPath { points, .. } = stroke else {
                return false;
            };
            points.iter().all(|p| {
                let (x, y) = crate::coords::normalized_to_screen(p.x, p.y, bounds);
                (window.left..window.left.saturating_add(window.width)).contains(&x)
                    && (window.top..window.top.saturating_add(window.height)).contains(&y)
            })
        })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn clock_has_all_numbers_and_correct_hands() {
        let strokes = paths(500, 500, 200, 3, 0, 2.).unwrap();
        for n in 1..=12 {
            assert!(strokes
                .iter()
                .any(|a| matches!(a,AgentAction::DragPath{label:Some(s),..} if s==&n.to_string())));
        }
        let end = |i: usize| match &strokes[strokes.len() - i] {
            AgentAction::DragPath { points, .. } => points.last().unwrap().clone(),
            _ => panic!(),
        };
        assert_eq!(end(2), AnnotationPoint { x: 594, y: 500 });
        assert_eq!(end(1), AnnotationPoint { x: 500, y: 228 });
        assert!(paths(500, 500, 300, 3, 0, 2.).is_err());
        assert!(paths(500, 500, 200, 12, 60, 1.).is_err());
    }
}
