use std::io::Cursor;
use std::time::Instant;

use base64::engine::general_purpose::STANDARD as BASE64;
use base64::Engine;
use image::codecs::jpeg::JpegEncoder;
use image::codecs::webp::WebPEncoder;
use image::imageops::FilterType;
use image::{DynamicImage, RgbaImage};
use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::coords::MonitorBounds;

pub const DEFAULT_TARGET_WIDTH: u32 = 1280;
pub const MAX_JPEG_BYTES: usize = 150 * 1024;
const GRID_W: u32 = 96;
const GRID_H: u32 = 54;
const TILE_COLS: usize = 12;
const TILE_ROWS: usize = 8;

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "lowercase")]
pub enum CaptureFormat {
    #[default]
    Jpeg,
    WebP,
}

impl CaptureFormat {
    pub fn mime_type(self) -> &'static str {
        match self {
            CaptureFormat::Jpeg => "image/jpeg",
            CaptureFormat::WebP => "image/webp",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CaptureFrame {
    pub base64_data: String,
    pub mime_type: String,
    pub width: u32,
    pub height: u32,
    pub payload_bytes: usize,
    pub monitor: MonitorBounds,
    pub changed: bool,
    pub diff_score: f32,
    pub capture_ms: u64,
}

#[derive(Debug, Error)]
pub enum CaptureError {
    #[error("No display monitor available")]
    NoMonitor,
    #[error("Screen capture failed: {0}")]
    Xcap(String),
    #[error("Image encoding failed: {0}")]
    Encode(String),
}

#[derive(Debug, Default)]
pub struct FrameDeduplicator {
    prev_grid: Vec<u8>,
    prev_dhash: u64,
    cached_base64: Option<String>,
    cached_payload_bytes: usize,
    cached_format: Option<CaptureFormat>,
    cached_width: u32,
    cached_height: u32,
    cached_bounds: Option<MonitorBounds>,
}

fn encode_jpeg_q(img: &DynamicImage, quality: u8) -> Result<Vec<u8>, CaptureError> {
    let rgb = img.to_rgb8();
    let mut encoded = Vec::with_capacity(48 * 1024);
    let mut encoder = JpegEncoder::new_with_quality(&mut encoded, quality);
    encoder
        .encode(
            rgb.as_raw(),
            img.width(),
            img.height(),
            image::ExtendedColorType::Rgb8,
        )
        .map_err(|e| CaptureError::Encode(e.to_string()))?;
    Ok(encoded)
}

fn resize_preserving_aspect(img: &DynamicImage, max_w: u32) -> DynamicImage {
    let target_w = max_w.max(64);
    if img.width() > target_w {
        let ratio = target_w as f64 / img.width() as f64;
        let target_h = ((img.height() as f64 * ratio).round() as u32).max(1);
        img.resize_exact(target_w, target_h, FilterType::Triangle)
    } else {
        img.clone()
    }
}

impl FrameDeduplicator {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn invalidate(&mut self) {
        self.prev_grid.clear();
        self.cached_base64 = None;
        self.cached_payload_bytes = 0;
    }

    pub fn process_rgba_image(
        &mut self,
        rgba: RgbaImage,
        bounds: MonitorBounds,
        format: CaptureFormat,
        max_width: u32,
        capture_elapsed_ms: u64,
    ) -> Result<CaptureFrame, CaptureError> {
        let dyn_img = DynamicImage::ImageRgba8(rgba);

        let grid_luma = dyn_img
            .resize_exact(GRID_W, GRID_H, FilterType::Triangle)
            .to_luma8()
            .into_raw();
        let dhash = compute_dhash(&dyn_img);

        let (diff_score, unchanged) = if self.prev_grid.len() == grid_luma.len() {
            let stats = compute_diff_stats(&self.prev_grid, &grid_luma);
            let hamming = (self.prev_dhash ^ dhash).count_ones();
            let same_cfg = self.cached_format == Some(format)
                && self.cached_bounds == Some(bounds)
                && self.cached_base64.is_some();
            let is_unchanged = same_cfg
                && stats.global_mad < 0.0012
                && stats.max_tile_mad < 0.025
                && stats.changed_pixels < 2
                && hamming == 0;
            (stats.max_tile_mad.max(stats.global_mad), is_unchanged)
        } else {
            (1.0, false)
        };

        if unchanged {
            if let Some(cached) = &self.cached_base64 {
                return Ok(CaptureFrame {
                    base64_data: cached.clone(),
                    mime_type: format.mime_type().to_string(),
                    width: self.cached_width,
                    height: self.cached_height,
                    payload_bytes: self.cached_payload_bytes,
                    monitor: bounds,
                    changed: false,
                    diff_score,
                    capture_ms: capture_elapsed_ms,
                });
            }
        }

        let mut scaled = resize_preserving_aspect(&dyn_img, max_width);
        let mut encoded = match format {
            CaptureFormat::Jpeg => {
                let mut buf = encode_jpeg_q(&scaled, 70)?;
                if buf.len() > MAX_JPEG_BYTES {
                    buf = encode_jpeg_q(&scaled, 52)?;
                }
                if buf.len() > MAX_JPEG_BYTES && scaled.width() > 960 {
                    scaled = resize_preserving_aspect(&dyn_img, 960);
                    buf = encode_jpeg_q(&scaled, 50)?;
                }
                buf
            }
            CaptureFormat::WebP => {
                let rgba8 = scaled.to_rgba8();
                let mut buf = Vec::with_capacity(64 * 1024);
                let encoder = WebPEncoder::new_lossless(Cursor::new(&mut buf));
                encoder
                    .encode(
                        rgba8.as_raw(),
                        scaled.width(),
                        scaled.height(),
                        image::ExtendedColorType::Rgba8,
                    )
                    .map_err(|e| CaptureError::Encode(e.to_string()))?;
                buf
            }
        };

        let out_w = scaled.width();
        let out_h = scaled.height();
        let payload_bytes = encoded.len();
        let b64 = BASE64.encode(&encoded);
        encoded.clear();

        self.prev_grid = grid_luma;
        self.prev_dhash = dhash;
        self.cached_base64 = Some(b64.clone());
        self.cached_payload_bytes = payload_bytes;
        self.cached_format = Some(format);
        self.cached_width = out_w;
        self.cached_height = out_h;
        self.cached_bounds = Some(bounds);

        Ok(CaptureFrame {
            base64_data: b64,
            mime_type: format.mime_type().to_string(),
            width: out_w,
            height: out_h,
            payload_bytes,
            monitor: bounds,
            changed: true,
            diff_score,
            capture_ms: capture_elapsed_ms,
        })
    }
}

struct DiffStats {
    global_mad: f32,
    max_tile_mad: f32,
    changed_pixels: usize,
}

fn compute_diff_stats(a: &[u8], b: &[u8]) -> DiffStats {
    let mut global_sum: u64 = 0;
    let mut changed_pixels: usize = 0;
    let mut tile_sums = [0u64; TILE_COLS * TILE_ROWS];
    let mut tile_counts = [0u64; TILE_COLS * TILE_ROWS];

    let gw = GRID_W as usize;
    let gh = GRID_H as usize;

    for y in 0..gh {
        let tr = (y * TILE_ROWS) / gh;
        for x in 0..gw {
            let idx = y * gw + x;
            let diff = a[idx].abs_diff(b[idx]);
            if diff >= 10 {
                changed_pixels += 1;
            }
            let diff64 = diff as u64;
            global_sum += diff64;

            let tc = (x * TILE_COLS) / gw;
            let tidx = tr * TILE_COLS + tc;
            tile_sums[tidx] += diff64;
            tile_counts[tidx] += 1;
        }
    }

    let global_mad = global_sum as f32 / (a.len().max(1) as f32 * 255.0);
    let max_tile_mad = tile_sums
        .iter()
        .zip(tile_counts.iter())
        .map(|(&s, &c)| {
            if c == 0 {
                0.0
            } else {
                s as f32 / (c as f32 * 255.0)
            }
        })
        .fold(0.0f32, f32::max);

    DiffStats {
        global_mad,
        max_tile_mad,
        changed_pixels,
    }
}

fn compute_dhash(img: &DynamicImage) -> u64 {
    let small = img
        .resize_exact(9, 8, FilterType::Nearest)
        .to_luma8()
        .into_raw();
    let mut hash = 0u64;
    let mut bit = 0u32;
    for row in 0..8 {
        for col in 0..8 {
            let left = small[row * 9 + col];
            let right = small[row * 9 + col + 1];
            if left > right {
                hash |= 1u64 << bit;
            }
            bit += 1;
        }
    }
    hash
}

fn monitor_to_bounds(monitor: &xcap::Monitor) -> MonitorBounds {
    MonitorBounds {
        origin_x: monitor.x().unwrap_or(0),
        origin_y: monitor.y().unwrap_or(0),
        width: monitor.width().unwrap_or(1920),
        height: monitor.height().unwrap_or(1080),
        scale_factor: monitor.scale_factor().unwrap_or(1.0),
    }
}

pub fn primary_monitor_bounds() -> Result<MonitorBounds, CaptureError> {
    let monitors = xcap::Monitor::all().map_err(|e| CaptureError::Xcap(e.to_string()))?;
    let monitor = monitors
        .iter()
        .find(|m| m.is_primary().unwrap_or(false))
        .or_else(|| monitors.first())
        .ok_or(CaptureError::NoMonitor)?;

    Ok(monitor_to_bounds(monitor))
}

pub fn capture_active_screen(
    dedup: &mut FrameDeduplicator,
    format: CaptureFormat,
    focus_point: Option<(i32, i32)>,
) -> Result<CaptureFrame, CaptureError> {
    let started = Instant::now();
    let monitor = if let Some((px, py)) = focus_point {
        xcap::Monitor::from_point(px, py).ok()
    } else {
        None
    };

    let monitor = match monitor {
        Some(m) => m,
        None => {
            let monitors = xcap::Monitor::all().map_err(|e| CaptureError::Xcap(e.to_string()))?;
            monitors
                .into_iter()
                .find(|m| m.is_primary().unwrap_or(false))
                .or_else(|| xcap::Monitor::all().ok().and_then(|v| v.into_iter().next()))
                .ok_or(CaptureError::NoMonitor)?
        }
    };

    let bounds = monitor_to_bounds(&monitor);
    let rgba = monitor
        .capture_image()
        .map_err(|e| CaptureError::Xcap(e.to_string()))?;
    let elapsed_ms = started.elapsed().as_millis() as u64;

    dedup.process_rgba_image(rgba, bounds, format, DEFAULT_TARGET_WIDTH, elapsed_ms)
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::Rgba;

    fn make_synthetic_frame(w: u32, h: u32, accent_x: u32) -> RgbaImage {
        let mut img = RgbaImage::new(w, h);
        for (x, y, px) in img.enumerate_pixels_mut() {
            let in_block = x >= accent_x && x < accent_x + 220 && y >= 200 && y < 420;
            if in_block {
                *px = Rgba([96, 165, 250, 255]);
            } else {
                *px = Rgba([(x % 200) as u8, (y % 180) as u8, 40, 255]);
            }
        }
        img
    }

    #[test]
    fn test_capture_1280_jpeg_q70_under_150kb_and_dedup() {
        let bounds = MonitorBounds::default();
        let mut dedup = FrameDeduplicator::new();

        let img1 = make_synthetic_frame(1920, 1080, 100);
        let f1 = dedup
            .process_rgba_image(img1.clone(), bounds, CaptureFormat::Jpeg, DEFAULT_TARGET_WIDTH, 12)
            .expect("jpeg encode");

        assert_eq!(f1.width, 1280);
        assert_eq!(f1.height, 720);
        assert_eq!(f1.mime_type, "image/jpeg");
        assert!(f1.payload_bytes <= MAX_JPEG_BYTES, "payload {} > 150KB", f1.payload_bytes);
        assert!(f1.changed);

        let decoded1 = BASE64.decode(&f1.base64_data).unwrap();
        assert_eq!(&decoded1[0..2], &[0xFF, 0xD8]);

        let f2 = dedup
            .process_rgba_image(img1, bounds, CaptureFormat::Jpeg, DEFAULT_TARGET_WIDTH, 9)
            .expect("dedup hit");
        assert!(!f2.changed);
        assert_eq!(f2.base64_data, f1.base64_data);

        let img3 = make_synthetic_frame(1920, 1080, 900);
        let f3 = dedup
            .process_rgba_image(img3, bounds, CaptureFormat::Jpeg, DEFAULT_TARGET_WIDTH, 14)
            .expect("changed frame");
        assert!(f3.changed);
        assert!(f3.diff_score > 0.01);
        assert_ne!(f3.base64_data, f1.base64_data);
    }

    #[test]
    fn test_small_local_ui_change_is_detected() {
        let bounds = MonitorBounds::default();
        let mut dedup = FrameDeduplicator::new();

        let base = RgbaImage::from_pixel(1920, 1080, Rgba([22, 22, 24, 255]));
        let f1 = dedup
            .process_rgba_image(base.clone(), bounds, CaptureFormat::Jpeg, DEFAULT_TARGET_WIDTH, 8)
            .unwrap();
        assert!(f1.changed);

        let mut small_edit = base;
        for y in 520..548 {
            for x in 940..968 {
                small_edit.put_pixel(x, y, Rgba([255, 255, 255, 255]));
            }
        }
        let f2 = dedup
            .process_rgba_image(small_edit, bounds, CaptureFormat::Jpeg, DEFAULT_TARGET_WIDTH, 8)
            .unwrap();
        assert!(f2.changed, "small 28x28 UI change must invalidate deduplication");
        assert_ne!(f2.base64_data, f1.base64_data);
    }

    #[test]
    fn test_webp_encoding_header() {
        let bounds = MonitorBounds::default();
        let mut dedup = FrameDeduplicator::new();
        let img = make_synthetic_frame(1280, 720, 300);
        let f = dedup
            .process_rgba_image(img, bounds, CaptureFormat::WebP, DEFAULT_TARGET_WIDTH, 5)
            .expect("webp encode");
        assert_eq!(f.mime_type, "image/webp");
        let bytes = BASE64.decode(&f.base64_data).unwrap();
        assert_eq!(&bytes[0..4], b"RIFF");
        assert_eq!(&bytes[8..12], b"WEBP");
    }
}
