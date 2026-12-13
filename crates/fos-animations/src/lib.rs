//! `fos-animations` — pure-Rust animation primitives for the FOS shell UI.
//!
//! This crate ports the FLIP (First, Last, Invert, Play) layout-transition
//! system previously implemented in JavaScript (`utils/animations.js`) into
//! DOM-free, deterministic Rust. It contains only *math*: given the first and
//! last bounding rectangles of an element plus a timing function, it produces
//! the intermediate transform values a renderer (Tauri/webview, native GPU
//! compositor, or WASM module) should apply per frame.
//!
//! Because it has no platform dependencies it compiles to `wasm32-unknown-unknown`,
//! letting the same code drive animations inside the webview shell today and a
//! fully-native compositor later.

use serde::{Deserialize, Serialize};

/// An axis-aligned rectangle in CSS-pixel space (mirrors `DOMRect`).
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
pub struct Rect {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

impl Rect {
    /// Construct a new rectangle.
    pub fn new(x: f64, y: f64, width: f64, height: f64) -> Self {
        Self { x, y, width, height }
    }
}

/// Easing curves ported from the JS animation utilities.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum Easing {
    /// Linear interpolation.
    Linear,
    /// Accelerating then decelerating (default; matches `ease-in-out` cubic).
    #[default]
    EaseInOut,
    /// Decelerating only (matches Apple-style "ease out").
    EaseOut,
    /// Springy overshoot, similar to popmotion's `spring` stiffness presets.
    Spring,
}

impl Easing {
    /// Evaluate the curve at normalized time `t` in `[0, 1]`.
    pub fn evaluate(&self, t: f64) -> f64 {
        let t = clamp01(t);
        match self {
            Easing::Linear => t,
            // Smoothstep — visually equivalent to a cubic ease-in-out.
            Easing::EaseInOut => t * t * (3.0 - 2.0 * t),
            // 1 - (1 - t)^3 — cubic ease-out.
            Easing::EaseOut => {
                let u = 1.0 - t;
                1.0 - u * u * u
            }
            // Damped cosine spring, normalized so f(0) == 0 and f(1) == 1 exactly.
            Easing::Spring => {
                if t >= 1.0 {
                    return 1.0;
                }
                let phase = std::f64::consts::FRAC_PI_4;
                let decay_at = |u: f64| (-6.0 * u).exp() * (10.0 * u - phase).cos();
                // g(t) = 1 - (d(t) - d(1)) / (d(0) - d(1)); d(0) = cos(-π/4), d(1) ≈ 0.0023·cos(10-π/4)
                let d0 = (-phase).cos();
                let d1 = decay_at(1.0);
                1.0 - (decay_at(t) - d1) / (d0 - d1)
            }
        }
    }
}

/// Clamp a value into `[0.0, 1.0]`.
fn clamp01(v: f64) -> f64 {
    if v.is_nan() {
        0.0
    } else if v < 0.0 {
        0.0
    } else if v > 1.0 {
        1.0
    } else {
        v
    }
}

/// Options controlling a FLIP transition (port of the JS `options` object).
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct FlipOptions {
    /// Transition duration in milliseconds.
    pub duration_ms: f64,
    /// Timing curve applied to normalized progress.
    pub easing: Easing,
    /// If true, animate scale changes; otherwise translate only.
    pub animate_scale: bool,
}

impl Default for FlipOptions {
    fn default() -> Self {
        Self {
            duration_ms: 300.0,
            easing: Easing::EaseInOut,
            animate_scale: true,
        }
    }
}

/// A single frame of a FLIP animation: the interpolated geometry between the
/// element's *first* and *last* rects at eased progress `p`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FlipFrame {
    /// Horizontal translation relative to the final position, in pixels.
    pub translate_x: f64,
    /// Vertical translation relative to the final position, in pixels.
    pub translate_y: f64,
    /// Width scale factor (1.0 == final size).
    pub scale_x: f64,
    /// Height scale factor (1.0 == final size).
    pub scale_y: f64,
    /// CSS-equivalent shorthand, e.g. `translate(4px, -2px) scale(0.9, 0.9)`.
    pub css_transform: String,
    /// Raw eased progress in `[0, 1]` (0 = at first rect, 1 = at last rect).
    pub progress: f64,
}

/// Compute all frames of a FLIP transition between two rects.
///
/// `steps` is the number of sampled intervals (e.g. one per vsync tick);
/// the returned vector has `steps + 1` entries.
pub fn flip_frames(first: &Rect, last: &Rect, opts: &FlipOptions, steps: usize) -> Vec<FlipFrame> {
    (0..=steps.max(1))
        .map(|i| {
            let raw = i as f64 / steps.max(1) as f64;
            flip_frame_at(first, last, opts, opts.easing.evaluate(raw))
        })
        .collect()
}

/// Compute the interpolated frame at eased progress `p` (`0.0` = first rect,
/// `1.0` = last rect).
pub fn flip_frame_at(first: &Rect, last: &Rect, opts: &FlipOptions, p: f64) -> FlipFrame {
    let p = clamp01(p);
    let x = first.x + (last.x - first.x) * p;
    let y = first.y + (last.y - first.y) * p;
    let w = first.width + (last.width - first.width) * p;
    let h = first.height + (last.height - first.height) * p;

    let (scale_x, scale_y) = if opts.animate_scale && last.width > 0.0 && last.height > 0.0 {
        (w / last.width, h / last.height)
    } else {
        (1.0, 1.0)
    };
    let translate_x = x - last.x;
    let translate_y = y - last.y;

    FlipFrame {
        translate_x,
        translate_y,
        scale_x,
        scale_y,
        css_transform: format!(
            "translate({:.2}px, {:.2}px) scale({:.4}, {:.4})",
            translate_x, translate_y, scale_x, scale_y
        ),
        progress: p,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn easing_endpoints() {
        for e in [Easing::Linear, Easing::EaseInOut, Easing::EaseOut, Easing::Spring] {
            assert!(e.evaluate(0.0).abs() < 1e-9, "{e:?} at 0");
            assert!((e.evaluate(1.0) - 1.0).abs() < 1e-9, "{e:?} at 1");
        }
    }

    #[test]
    fn flip_identity_when_rects_equal() {
        let r = Rect::new(10.0, 20.0, 100.0, 50.0);
        let f = flip_frame_at(&r, &r, &FlipOptions::default(), 0.5);
        assert_eq!((f.translate_x, f.translate_y), (0.0, 0.0));
        assert_eq!((f.scale_x, f.scale_y), (1.0, 1.0));
    }

    #[test]
    fn flip_endpoints_match_target() {
        let first = Rect::new(0.0, 0.0, 200.0, 200.0);
        let last = Rect::new(100.0, 50.0, 100.0, 100.0);
        let opts = FlipOptions::default();

        let start = flip_frame_at(&first, &last, &opts, 0.0);
        assert_eq!((start.translate_x, start.translate_y), (-100.0, -50.0));
        assert_eq!((start.scale_x, start.scale_y), (2.0, 2.0));

        let end = flip_frame_at(&first, &last, &opts, 1.0);
        assert_eq!((end.translate_x, end.translate_y), (0.0, 0.0));
        assert_eq!((end.scale_x, end.scale_y), (1.0, 1.0));
    }

    #[test]
    fn frames_are_monotonic_in_progress() {
        let first = Rect::new(0.0, 0.0, 400.0, 400.0);
        let last = Rect::new(50.0, 50.0, 200.0, 200.0);
        let frames = flip_frames(&first, &last, &FlipOptions::default(), 10);
        assert_eq!(frames.len(), 11);
        for w in frames.windows(2) {
            assert!(w[1].progress >= w[0].progress);
        }
    }
}
