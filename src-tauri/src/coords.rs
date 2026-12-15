use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq)]
pub struct MonitorBounds {
    pub origin_x: i32,
    pub origin_y: i32,
    pub width: u32,
    pub height: u32,
    pub scale_factor: f32,
}

impl Default for MonitorBounds {
    fn default() -> Self {
        Self {
            origin_x: 0,
            origin_y: 0,
            width: 1920,
            height: 1080,
            scale_factor: 1.0,
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "lowercase")]
pub enum MouseSpeed {
    Slow,
    #[default]
    Normal,
    Fast,
    Ultra,
}

impl MouseSpeed {
    pub fn total_duration_ms(self) -> u64 {
        match self {
            MouseSpeed::Slow => 280,
            MouseSpeed::Normal => 105,
            MouseSpeed::Fast => 58,
            MouseSpeed::Ultra => 20,
        }
    }

    pub fn step_count(self) -> usize {
        match self {
            MouseSpeed::Slow => 28,
            MouseSpeed::Normal => 13,
            MouseSpeed::Fast => 8,
            MouseSpeed::Ultra => 4,
        }
    }

    pub fn step_delay_ms(self) -> u64 {
        let steps = self.step_count() as u64;
        (self.total_duration_ms() / steps.max(1)).max(1)
    }
}

/// Converts normalized `0..=1000` coordinates into absolute monitor screen coordinates.
pub fn normalized_to_screen(nx: u16, ny: u16, bounds: &MonitorBounds) -> (i32, i32) {
    let clamped_x = nx.min(1000) as f64 / 1000.0;
    let clamped_y = ny.min(1000) as f64 / 1000.0;

    let max_dx = bounds.width.saturating_sub(1) as f64;
    let max_dy = bounds.height.saturating_sub(1) as f64;

    let sx = bounds.origin_x + (clamped_x * max_dx).round() as i32;
    let sy = bounds.origin_y + (clamped_y * max_dy).round() as i32;
    (sx, sy)
}

/// Converts absolute screen coordinates into clamped `0..=1000` normalized coordinates.
pub fn screen_to_normalized(sx: i32, sy: i32, bounds: &MonitorBounds) -> (u16, u16) {
    let w = bounds.width.saturating_sub(1).max(1) as f64;
    let h = bounds.height.saturating_sub(1).max(1) as f64;

    let rx = ((sx - bounds.origin_x) as f64 / w) * 1000.0;
    let ry = ((sy - bounds.origin_y) as f64 / h) * 1000.0;

    let nx = rx.clamp(0.0, 1000.0).round() as u16;
    let ny = ry.clamp(0.0, 1000.0).round() as u16;
    (nx, ny)
}

/// Normalizes a screen bounding rectangle `(left, top, right, bottom)` to `(center_x, center_y, width, height)` in `0..=1000`.
pub fn rect_to_normalized(
    left: i32,
    top: i32,
    right: i32,
    bottom: i32,
    bounds: &MonitorBounds,
) -> (u16, u16, u16, u16) {
    let min_x = left.min(right);
    let max_x = left.max(right);
    let min_y = top.min(bottom);
    let max_y = top.max(bottom);

    let center_x_px = min_x + (max_x - min_x) / 2;
    let center_y_px = min_y + (max_y - min_y) / 2;
    let (cx, cy) = screen_to_normalized(center_x_px, center_y_px, bounds);

    let total_w = bounds.width.max(1) as f64;
    let total_h = bounds.height.max(1) as f64;
    let nw = (((max_x - min_x).max(0) as f64 / total_w) * 1000.0)
        .clamp(0.0, 1000.0)
        .round() as u16;
    let nh = (((max_y - min_y).max(0) as f64 / total_h) * 1000.0)
        .clamp(0.0, 1000.0)
        .round() as u16;

    (cx, cy, nw, nh)
}

/// Generates a smooth cubic ease-in-out cursor path between `start` and `end`.
/// Always ends strictly on `end`.
pub fn interpolate_mouse_path(
    start: (i32, i32),
    end: (i32, i32),
    speed: MouseSpeed,
) -> Vec<(i32, i32)> {
    if start == end {
        return vec![end];
    }

    let steps = speed.step_count().max(1);
    let mut points = Vec::with_capacity(steps);
    let dx = (end.0 - start.0) as f64;
    let dy = (end.1 - start.1) as f64;

    for i in 1..=steps {
        if i == steps {
            points.push(end);
        } else {
            let t = i as f64 / steps as f64;
            // Cubic ease-in-out: 3t^2 - 2t^3
            let eased = t * t * (3.0 - 2.0 * t);
            let px = start.0 + (dx * eased).round() as i32;
            let py = start.1 + (dy * eased).round() as i32;
            points.push((px, py));
        }
    }

    points
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_primary_monitor_normalization_and_inverse() {
        let bounds = MonitorBounds {
            origin_x: 0,
            origin_y: 0,
            width: 1920,
            height: 1080,
            scale_factor: 1.0,
        };

        assert_eq!(normalized_to_screen(0, 0, &bounds), (0, 0));
        assert_eq!(normalized_to_screen(1000, 1000, &bounds), (1919, 1079));

        let mid = normalized_to_screen(500, 500, &bounds);
        assert!((mid.0 - 960).abs() <= 1);
        assert!((mid.1 - 540).abs() <= 1);

        let back = screen_to_normalized(mid.0, mid.1, &bounds);
        assert!((back.0 as i32 - 500).abs() <= 1);
        assert!((back.1 as i32 - 500).abs() <= 1);
    }

    #[test]
    fn test_negative_offset_multimonitor_bounds() {
        let bounds = MonitorBounds {
            origin_x: -2560,
            origin_y: -100,
            width: 2560,
            height: 1440,
            scale_factor: 2.0,
        };

        assert_eq!(normalized_to_screen(0, 0, &bounds), (-2560, -100));
        assert_eq!(normalized_to_screen(1000, 1000, &bounds), (-1, 1339));
        assert_eq!(screen_to_normalized(-2560, -100, &bounds), (0, 0));
        assert_eq!(screen_to_normalized(-1, 1339, &bounds), (1000, 1000));
    }

    #[test]
    fn test_clamping_out_of_range_values() {
        let bounds = MonitorBounds::default();
        assert_eq!(normalized_to_screen(5000, 9999, &bounds), (1919, 1079));
        assert_eq!(screen_to_normalized(-200, -50, &bounds), (0, 0));
        assert_eq!(screen_to_normalized(9000, 9000, &bounds), (1000, 1000));
    }

    #[test]
    fn test_rect_to_normalized_center_and_size() {
        let bounds = MonitorBounds {
            origin_x: 0,
            origin_y: 0,
            width: 1000,
            height: 1000,
            scale_factor: 1.0,
        };
        let (cx, cy, w, h) = rect_to_normalized(100, 200, 300, 400, &bounds);
        assert_eq!((cx, cy, w, h), (200, 300, 200, 200));
    }

    #[test]
    fn test_interpolate_mouse_path_speeds_and_endpoints() {
        let start = (100, 100);
        let end = (900, 700);

        let slow = interpolate_mouse_path(start, end, MouseSpeed::Slow);
        let normal = interpolate_mouse_path(start, end, MouseSpeed::Normal);
        let fast = interpolate_mouse_path(start, end, MouseSpeed::Fast);
        let ultra = interpolate_mouse_path(start, end, MouseSpeed::Ultra);

        assert_eq!(slow.len(), MouseSpeed::Slow.step_count());
        assert_eq!(normal.len(), MouseSpeed::Normal.step_count());
        assert_eq!(fast.len(), MouseSpeed::Fast.step_count());
        assert_eq!(ultra.len(), MouseSpeed::Ultra.step_count());

        assert_eq!(*slow.last().unwrap(), end);
        assert_eq!(*normal.last().unwrap(), end);
        assert_eq!(*fast.last().unwrap(), end);
        assert_eq!(*ultra.last().unwrap(), end);
        assert_eq!(
            interpolate_mouse_path(end, end, MouseSpeed::Normal),
            vec![end]
        );
    }
}
