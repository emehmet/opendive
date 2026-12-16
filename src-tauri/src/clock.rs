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
        || r < 20.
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

/// Recognise only single-purpose drawing requests. Unknown qualifiers, negation,
/// questions and additional tasks must stay with the normal planner.
pub fn request(goal: &str) -> Option<(bool, u8, u8)> {
    if goal.contains('?') {
        return None;
    }
    let normalized = goal.replace('İ', "i").to_lowercase().replace('’', "'");
    let mut paint = false;
    let mut draw = false;
    let mut clock = false;
    let mut time = None;
    for word in normalized
        .split_whitespace()
        .map(|w| w.trim_matches([',', '.', '!', ';']))
    {
        match word {
            "paint" | "paint'i" | "painti" | "paint'te" | "paintte" | "mspaint" | "paint'ta" => {
                paint = true
            }
            "çiz" | "çiziver" | "ciz" | "draw" => draw = true,
            "saat" | "saati" | "clock" => clock = true,
            "aç" | "açıp" | "açsana" | "ve" | "bir" | "bana" | "lütfen" | "analog" | "duvar"
            | "rakamlı" | "rakamları" | "rakamlar" | "sayıları" | "sayılar" | "da" | "de"
            | "olan" | "olsun" | "gösteren" | "numaralı" | "open" | "in" | "and" | "a"
            | "numbered" | "with" | "numbers" | "an" | "please" | "showing" | "at" => {}
            w if w.contains(':') && time.is_none() => {
                let (h, m) = w.split_once(':')?;
                if h.len() > 2 || m.len() != 2 {
                    return None;
                }
                let (hour, minute) = (h.parse::<u8>().ok()?, m.parse::<u8>().ok()?);
                if hour > 23 || minute > 59 {
                    return None;
                }
                time = Some((hour, minute));
            }
            _ => return None,
        }
    }
    let (h, m) = time.unwrap_or((10, 10));
    (draw && clock).then_some((paint, h, m))
}

/// Find a large, uninterrupted white rectangle below the Paint ribbon. Scan
/// whole tiles, not the downscaled image with numbered accessibility badges.
/// Heights and a monotone stack give the largest rectangle in one pass.
fn blank_rect(
    img: &image::RgbaImage,
    b: &crate::coords::MonitorBounds,
    w: &crate::platform_win::WindowInfo,
) -> Option<(u32, u32, u32, u32)> {
    if !w.is_foreground
        || w.minimized
        || img.dimensions() != (b.width, b.height)
        || w.width < 200
        || w.height < 300
    {
        return None;
    }
    let left = (w.left - b.origin_x + 12).max(0) as u32;
    let top = (w.top - b.origin_y + ((w.height / 5).max(155))).max(0) as u32;
    let right = (w.left - b.origin_x + w.width - 12).clamp(0, b.width as i32) as u32;
    let bottom = (w.top - b.origin_y + w.height - 48).clamp(0, b.height as i32) as u32;
    const TILE: u32 = 8;
    let cols = (right.checked_sub(left)? / TILE) as usize;
    let rows = bottom.checked_sub(top)? / TILE;
    let mut heights = vec![0u32; cols + 1];
    let mut stack = Vec::<(usize, u32)>::with_capacity(cols);
    let mut best = None;
    let mut score = 0u64;
    for row in 0..rows {
        stack.clear();
        let y = top + row * TILE;
        for (col, h) in heights.iter_mut().enumerate() {
            if col < cols {
                let x = left + col as u32 * TILE;
                let white = (y..y + TILE).all(|py| {
                    (x..x + TILE).all(|px| {
                        let [r, g, b, _] = img.get_pixel(px, py).0;
                        r >= 250 && g >= 250 && b >= 250
                    })
                });
                *h = if white { *h + TILE } else { 0 };
            }
            let mut start = col;
            while stack.last().is_some_and(|&(_, height)| height > *h) {
                let (i, height) = stack.pop()?;
                start = i;
                let width = (col - i) as u32 * TILE;
                let area = u64::from(width) * u64::from(height);
                if width.min(height) >= 180 && area > score {
                    score = area;
                    best = Some((left + i as u32 * TILE, y + TILE - height, width, height));
                }
            }
            if *h > 0 && stack.last().is_none_or(|&(_, height)| height < *h) {
                stack.push((start, *h));
            }
        }
    }
    best
}

pub fn fit_blank(
    img: &image::RgbaImage,
    b: &crate::coords::MonitorBounds,
    w: &crate::platform_win::WindowInfo,
    requested: &AgentAction,
) -> Option<Vec<AgentAction>> {
    use crate::coords::{normalized_to_screen, screen_to_normalized};
    let AgentAction::DrawClock {
        x,
        y,
        radius,
        hour,
        minute,
    } = *requested
    else {
        return None;
    };
    let (left, top, width, height) = blank_rect(img, b, w)?;
    let (sx, sy) = normalized_to_screen(x, y, b);
    let (dx, dy) = (sx - b.origin_x - left as i32, sy - b.origin_y - top as i32);
    let margin = dx.min(dy).min(width as i32 - dx).min(height as i32 - dy);
    let desired = f64::from(radius) * f64::from(b.width) / 1000.;
    let (cx, cy) = if f64::from(margin) > desired + 14. {
        (x, y)
    } else {
        screen_to_normalized(
            b.origin_x + (left + width / 2) as i32,
            b.origin_y + (top + height / 2) as i32,
            b,
        )
    };
    let max_radius = ((width.min(height) / 2 - 14) * 1000 / b.width) as u16;
    if u32::from(radius.min(max_radius)) * b.width < 70_000 {
        return None;
    }
    let strokes = paths(
        cx,
        cy,
        radius.min(max_radius),
        hour,
        minute,
        f64::from(b.width) / f64::from(b.height),
    )
    .ok()?;
    fits_window(&strokes, b, w).then_some(strokes)
}

/// Re-read the actual foreground process and pixels just before input.
/// A stale UIA title alone must never authorize drawing into another app.
pub fn prepare(
    hwnd: isize,
    pid: u32,
    index: usize,
    expected: crate::coords::MonitorBounds,
    requested: AgentAction,
) -> Option<Vec<AgentAction>> {
    let (img, b, idx, monitors, _) = crate::capture::capture_monitor_raw(Some(index), None).ok()?;
    if index != idx || b != expected {
        return None;
    }
    let win = crate::platform_win::list_visible_windows(&monitors)
        .into_iter()
        .find(|w| {
            w.hwnd == hwnd
                && w.process_id == pid
                && w.is_foreground
                && crate::platform_win::is_paint_window(w)
        })?;
    fit_blank(&img, &b, &win, &requested)
}

/// Check that the outline actually left ink, without retrying on a changed canvas.
fn ink_visible(
    img: &image::RgbaImage,
    b: &crate::coords::MonitorBounds,
    outline: &[AnnotationPoint],
) -> bool {
    if outline.is_empty() || img.dimensions() != (b.width, b.height) {
        return false;
    }
    let hits = outline
        .iter()
        .filter(|p| {
            let (x, y) = crate::coords::normalized_to_screen(p.x, p.y, b);
            let (x, y) = (x - b.origin_x, y - b.origin_y);
            (y - 4..=y + 4).any(|py| {
                (x - 4..=x + 4).any(|px| {
                    img.get_pixel_checked(px as u32, py as u32)
                        .is_some_and(|pixel| pixel.0[..3].iter().any(|v| *v < 210))
                })
            })
        })
        .count();
    hits * 3 >= outline.len() * 2
}

pub fn verify(
    hwnd: isize,
    pid: u32,
    index: usize,
    expected: crate::coords::MonitorBounds,
    strokes: &[AgentAction],
) -> bool {
    let Ok((img, b, idx, monitors, _)) = crate::capture::capture_monitor_raw(Some(index), None)
    else {
        return false;
    };
    index == idx
        && expected == b
        && crate::platform_win::list_visible_windows(&monitors)
            .iter()
            .any(|w| {
                w.hwnd == hwnd
                    && w.process_id == pid
                    && w.is_foreground
                    && crate::platform_win::is_paint_window(w)
            })
        && !strokes.is_empty()
        && strokes
            .iter()
            .all(|a| matches!(a,AgentAction::DragPath{points,..} if ink_visible(&img,&b,points)))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn direct_clock_requires_unambiguous_request() {
        for req in [
            "Paint aç ve rakamlı saat çiz",
            "Paint’te saat çiz rakamlar da olsun",
            "Open Paint and draw a clock",
        ] {
            assert_eq!(request(req), Some((true, 10, 10)));
        }
        assert_eq!(request("draw a clock showing 14:45"), Some((false, 14, 45)));
        for req in [
            "Paint aç ama saat çizme",
            "saat çiz?",
            "saat çiz ve kaydet",
            "draw a clock at 25:61",
            "paint aç",
            "what time is it",
        ] {
            assert_eq!(request(req), None);
        }
    }

    #[test]
    fn adapts_to_visible_canvas_and_checks_ink_on_secondary_monitor() {
        let b = crate::coords::MonitorBounds {
            origin_x: -1280,
            origin_y: 0,
            width: 1280,
            height: 800,
            scale_factor: 1.,
        };
        let mut w = crate::platform_win::WindowInfo {
            hwnd: 1,
            process_id: 42,
            title: "Adsız — Paint".into(),
            monitor_index: Some(1),
            left: -1280,
            top: 0,
            width: 1280,
            height: 800,
            minimized: false,
            is_foreground: true,
        };
        let request = AgentAction::DrawClock {
            x: 100,
            y: 100,
            radius: 450,
            hour: 10,
            minute: 10,
        };
        let dark = image::Rgba([40, 40, 40, 255]);
        let mut img = image::RgbaImage::from_pixel(1280, 800, dark);
        assert!(fit_blank(&img, &b, &w, &request).is_none());
        for y in 250..710 {
            for x in 550..1150 {
                img.put_pixel(x, y, image::Rgba([255; 4]));
            }
        }
        let strokes = fit_blank(&img, &b, &w, &request).unwrap();
        for stroke in &strokes {
            let AgentAction::DragPath { points, .. } = stroke else {
                panic!()
            };
            for p in points {
                let (x, y) = crate::coords::normalized_to_screen(p.x, p.y, &b);
                assert!((550..1150).contains(&(x - b.origin_x)) && (250..710).contains(&y));
            }
        }
        let AgentAction::DragPath { points, .. } = &strokes[0] else {
            panic!()
        };
        assert!(!ink_visible(&img, &b, points));
        for p in points {
            let (x, y) = crate::coords::normalized_to_screen(p.x, p.y, &b);
            img.put_pixel((x - b.origin_x) as u32, y as u32, dark);
        }
        assert!(ink_visible(&img, &b, points));
        w.minimized = true;
        assert!(fit_blank(&img, &b, &w, &request).is_none());
        w.minimized = false;
        w.is_foreground = false;
        assert!(fit_blank(&img, &b, &w, &request).is_none());
    }

    #[cfg(target_os = "linux")]
    #[test]
    #[ignore = "Requires a private Xvfb server. Run sh tests/test_clock.sh"]
    fn clock_canvas() {
        use crate::input::{execute_batch, BatchOutcome, EnigoInputDriver};
        use std::{
            io::{BufRead, BufReader},
            process::{Command, Stdio},
            sync::atomic::AtomicBool,
            time::{Duration, Instant},
        };
        let display = std::env::var("DISPLAY").unwrap();
        assert_eq!(std::env::var("OD_TEST_DISPLAY"), Ok(display.clone()));
        assert!(display.starts_with(':') && std::env::var_os("WAYLAND_DISPLAY").is_none());
        let mut child = Command::new("python3")
            .arg("../tests/clock_fixture.py")
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let mut reply = BufReader::new(child.stdout.take().unwrap()).lines();
        assert_eq!(reply.next().unwrap().unwrap(), "ready");
        let (before, b, ..) = crate::capture::capture_monitor_raw(Some(0), None).unwrap();
        let w = crate::platform_win::WindowInfo {
            hwnd: 1,
            process_id: child.id(),
            title: "Fixture".into(),
            monitor_index: Some(0),
            left: 0,
            top: 0,
            width: 1000,
            height: 1000,
            minimized: false,
            is_foreground: true,
        };
        let strokes = fit_blank(
            &before,
            &b,
            &w,
            &AgentAction::DrawClock {
                x: 500,
                y: 550,
                radius: 175,
                hour: 10,
                minute: 10,
            },
        )
        .unwrap();
        let mut driver = EnigoInputDriver::new(None).unwrap();
        let start = Instant::now();
        let outcome = execute_batch(
            &strokes,
            &b,
            crate::coords::MouseSpeed::Ultra,
            &AtomicBool::new(false),
            &AtomicBool::new(true),
            None,
            &mut driver,
            &mut |_| {},
        )
        .unwrap();
        println!("{} strokes in {:?}", strokes.len(), start.elapsed());
        std::thread::sleep(Duration::from_millis(150));
        let (after, ..) = crate::capture::capture_monitor_raw(Some(0), None).unwrap();
        child.kill().unwrap();
        child.wait().unwrap();
        assert_eq!(
            outcome,
            BatchOutcome::Completed {
                executed: strokes.len()
            }
        );
        for a in strokes {
            let AgentAction::DragPath { points, label } = a else {
                panic!()
            };
            assert!(!ink_visible(&before, &b, &points));
            assert!(ink_visible(&after, &b, &points), "missing {label:?}");
        }
    }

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
