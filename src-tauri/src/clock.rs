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
        (0..=64)
            .map(|i| {
                let (a, b) = radial(i as f64 / 64., 1.);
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

/// Some Paint input paths only preserve the press and release coordinates.
/// A closed drag then vanishes and every digit turns into its chord. Keep each
/// edge independent, while retaining the original geometry for verification.
fn edges(strokes: &[AgentAction]) -> Vec<AgentAction> {
    let mut result = Vec::new();
    for stroke in strokes {
        if let AgentAction::DragPath { points, .. } = stroke {
            for pair in points.windows(2).filter(|p| p[0] != p[1]) {
                result.push(AgentAction::DragPath {
                    points: pair.to_vec(),
                    label: None,
                });
            }
        }
    }
    result
}

/// Check the first 45 degrees before sending the rest. Do not retry or undo
/// on an unknown canvas. Use the usual cancellation, focus and takeover guards.
pub fn draw(
    strokes: &[AgentAction],
    bounds: &crate::coords::MonitorBounds,
    cancel: &std::sync::atomic::AtomicBool,
    autonomous: &std::sync::atomic::AtomicBool,
    driver: &mut dyn crate::input::InputDriver,
    check: impl FnOnce(&[AgentAction]) -> bool,
    tr: bool,
) -> Result<crate::input::BatchOutcome, String> {
    use crate::input::{execute_batch, BatchOutcome};
    use std::sync::atomic::Ordering;
    let lines = edges(strokes);
    if lines.len() < 8 {
        return Err("Invalid clock geometry".into());
    }
    let (arc, rest) = lines.split_at(8);
    let run = |batch: &[AgentAction], d: &mut dyn crate::input::InputDriver| {
        execute_batch(
            batch,
            bounds,
            crate::coords::MouseSpeed::Ultra,
            cancel,
            autonomous,
            Some(1),
            d,
            &mut |_| {},
        )
    };
    let first = run(arc, driver)?;
    if !matches!(first, BatchOutcome::Completed { .. }) {
        return Ok(first);
    }
    let pos = driver.cursor_location().ok();
    std::thread::sleep(std::time::Duration::from_millis(100));
    let stopped = || cancel.load(Ordering::SeqCst) || !autonomous.load(Ordering::SeqCst);
    let visible = !stopped() && check(arc);
    if stopped() {
        return Ok(BatchOutcome::Cancelled {
            executed: arc.len(),
        });
    }
    if !visible {
        return Err(if tr {
            "İlk yay görünmedi. Paint’te koyu renkli kalem veya fırça seçin."
        } else {
            "First arc missing. Select a dark pencil or brush in Paint."
        }
        .into());
    }
    if let (Some((x, y)), Ok((u, v))) = (pos, driver.cursor_location()) {
        if x.abs_diff(u) > 35 || y.abs_diff(v) > 35 {
            return Ok(BatchOutcome::UserTakeover {
                executed: arc.len(),
            });
        }
    }
    Ok(match run(rest, driver)? {
        BatchOutcome::Completed { .. } => BatchOutcome::Completed {
            executed: lines.len(),
        },
        BatchOutcome::Cancelled { executed } => BatchOutcome::Cancelled {
            executed: executed + arc.len(),
        },
        BatchOutcome::UserTakeover { executed } => BatchOutcome::UserTakeover {
            executed: executed + arc.len(),
        },
    })
}

/// Sample the interiors too. Checking only vertices would accept isolated dots.
fn ink_visible(
    img: &image::RgbaImage,
    b: &crate::coords::MonitorBounds,
    points: &[AnnotationPoint],
) -> bool {
    if points.len() < 2 || img.dimensions() != (b.width, b.height) {
        return false;
    }
    let screen = |p: &AnnotationPoint| {
        let (x, y) = crate::coords::normalized_to_screen(p.x, p.y, b);
        (x - b.origin_x, y - b.origin_y)
    };
    let ink = |x: i32, y: i32| {
        (y - 2..=y + 2).any(|py| {
            (x - 2..=x + 2).any(|px| {
                img.get_pixel_checked(px as u32, py as u32)
                    .is_some_and(|pixel| pixel.0[..3].iter().any(|v| *v < 210))
            })
        })
    };
    let mut hits = 0;
    let mut samples = 0;
    for edge in points.windows(2) {
        let (x, y) = screen(&edge[0]);
        let (u, v) = screen(&edge[1]);
        let n = ((u - x).abs().max((v - y).abs()) / 4).max(2);
        for i in 0..=n {
            hits += i32::from(ink(x + (u - x) * i / n, y + (v - y) * i / n));
            samples += 1;
        }
    }
    hits * 5 >= samples * 4
}

fn visible(
    img: &image::RgbaImage,
    b: &crate::coords::MonitorBounds,
    strokes: &[AgentAction],
) -> bool {
    // A solid fill would also match every ink sample. Check a point just
    // inside the top of the face, away from the numbers and the hands.
    let Some(AgentAction::DragPath { points, .. }) = strokes.first() else {
        return false;
    };
    let Some(top) = points.first() else {
        return false;
    };
    let (x, y) = crate::coords::normalized_to_screen(top.x, top.y, b);
    let gap = (x - b.origin_x + 9, y - b.origin_y + 10);
    let clean = img
        .get_pixel_checked(gap.0 as u32, gap.1 as u32)
        .is_some_and(|p| p.0[..3].iter().all(|v| *v >= 240));
    clean
        && strokes
            .iter()
            .all(|a| matches!(a,AgentAction::DragPath{points,..} if ink_visible(img,b,points)))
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
        && visible(&img, &b, strokes)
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
        // Sparse dots around a circle are not a continuous outline.
        assert!(!ink_visible(&img, &b, points));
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
        use crate::input::{BatchOutcome, EnigoInputDriver};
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
        let probe = crate::feedback::Probe::new(&before, b);
        let cancel = tokio_util::sync::CancellationToken::new();
        assert_eq!(
            probe.observe(0, 105, &cancel),
            crate::feedback::Effect::Quiet
        );
        let mut driver = EnigoInputDriver::new(None).unwrap();
        let start = Instant::now();
        let outcome = draw(
            &strokes,
            &b,
            &AtomicBool::new(false),
            &AtomicBool::new(true),
            &mut driver,
            |arc| {
                let (partial, ..) = crate::capture::capture_monitor_raw(Some(0), None).unwrap();
                visible(&partial, &b, arc)
            },
            false,
        );
        println!("{} edges in {:?}", edges(&strokes).len(), start.elapsed());
        std::thread::sleep(Duration::from_millis(150));
        let reaction = probe.observe(0, 240, &cancel);
        let (after, ..) = crate::capture::capture_monitor_raw(Some(0), None).unwrap();
        if let Some(path) = std::env::var_os("OD_CLOCK_SNAPSHOT") {
            after.save(path).unwrap();
        }
        child.kill().unwrap();
        child.wait().unwrap();
        assert!(matches!(reaction, crate::feedback::Effect::Changed(_)));
        assert_eq!(
            outcome.unwrap(),
            BatchOutcome::Completed {
                executed: edges(&strokes).len()
            }
        );
        assert!(visible(&after, &b, &strokes));
        for a in strokes {
            let AgentAction::DragPath { points, label } = a else {
                panic!()
            };
            assert!(!ink_visible(&before, &b, &points));
            assert!(ink_visible(&after, &b, &points), "missing {label:?}");
        }
    }

    #[test]
    fn closed_face_and_digits_keep_all_edges_when_only_endpoints_arrive() {
        let plan = paths(500, 500, 175, 10, 10, 1.).unwrap();
        let lines = edges(&plan);
        assert!(lines.iter().all(|a| matches!(a,AgentAction::DragPath{points,..} if points.len()==2 && points[0]!=points[1])));
        let b = crate::coords::MonitorBounds {
            width: 1000,
            height: 1000,
            ..Default::default()
        };
        let mut img = image::RgbaImage::from_pixel(1000, 1000, image::Rgba([255; 4]));
        let render = |img: &mut image::RgbaImage, actions: &[AgentAction]| {
            for action in actions {
                let AgentAction::DragPath { points, .. } = action else {
                    panic!()
                };
                let coord = |p: &AnnotationPoint| crate::coords::normalized_to_screen(p.x, p.y, &b);
                let (x, y) = coord(&points[0]);
                let (u, v) = coord(points.last().unwrap());
                for i in 0..=256 {
                    img.put_pixel(
                        (x + (u - x) * i / 256) as u32,
                        (y + (v - y) * i / 256) as u32,
                        image::Rgba([0; 4]),
                    );
                }
            }
        };
        render(&mut img, &plan);
        assert!(!visible(&img, &b, &plan));
        img.fill(255);
        render(&mut img, &lines);
        assert!(visible(&img, &b, &plan));
        img.fill(0);
        assert!(!visible(&img, &b, &plan));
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
