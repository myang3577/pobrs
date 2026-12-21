//! Converts wheel and pinch input to camera zoom factors.

use gpui::{ScrollEvent, px};

use crate::tabs::tree::canvas::view::SHIFT_ZOOM_STEPS;

/// The pixels of one line of a line-based wheel.
const WHEEL_LINE: f32 = 24.0;

/// The wheel delta whose zoom is the largest, in pixels.
const MAX_WHEEL_DELTA: f64 = 240.0;
const WHEEL_ZOOM_SENSITIVITY: f64 = 0.0018;
/// The zoom factor range of one pinch event, so that a large delta cannot flip or zero the scale.
const MIN_PINCH_ZOOM: f64 = 0.5;
const MAX_PINCH_ZOOM: f64 = 2.0;

/// The zoom factor of a wheel or trackpad scroll. `None` when it does not move up or down.
pub(crate) fn scroll_zoom_factor(event: &ScrollEvent) -> Option<f64> {
    let delta = event.delta.pixel_delta(px(WHEEL_LINE));
    // On macOS AppKit translates Shift+vertical-wheel into horizontal delta.x.
    let dy = if delta.y != px(0.0) {
        delta.y
    } else if event.modifiers.shift && delta.x != px(0.0) {
        delta.x
    } else {
        return None;
    };
    Some(wheel_zoom_factor(-f64::from(dy), event.modifiers.shift))
}

/// The zoom factor of a wheel move of `delta_y` pixels: down zooms out. Holding Shift zooms
/// [`SHIFT_ZOOM_STEPS`] steps.
pub(crate) fn wheel_zoom_factor(delta_y: f64, shift: bool) -> f64 {
    let base = (-delta_y.clamp(-MAX_WHEEL_DELTA, MAX_WHEEL_DELTA) * WHEEL_ZOOM_SENSITIVITY).exp();
    if shift {
        base.powi(SHIFT_ZOOM_STEPS)
    } else {
        base
    }
}

/// The zoom factor of a pinch event of `delta`, where 0.1 zooms in 10%. `None` for no zoom.
pub(crate) fn pinch_zoom_factor(delta: f32) -> Option<f64> {
    (delta.is_finite() && delta != 0.0)
        .then(|| (1.0 + f64::from(delta)).clamp(MIN_PINCH_ZOOM, MAX_PINCH_ZOOM))
}

/// The share of the view that one zoom-out event can expose on one side: the largest step of an
/// unmodified wheel event, about a view edge. Pinch events up to this step are covered too.
pub(crate) fn zoom_out_margin() -> f64 {
    wheel_zoom_factor(MAX_WHEEL_DELTA, false).recip() - 1.0
}

#[cfg(test)]
mod tests {
    use super::{pinch_zoom_factor, wheel_zoom_factor};

    #[test]
    fn zooms_out_on_a_wheel_move_down() {
        assert!(wheel_zoom_factor(100.0, false) < 1.0);
        assert!(wheel_zoom_factor(-100.0, false) > 1.0);
        assert!((wheel_zoom_factor(1e6, false) - wheel_zoom_factor(240.0, false)).abs() < 1e-12);
        let single = wheel_zoom_factor(-100.0, false);
        let shifted = wheel_zoom_factor(-100.0, true);
        assert!((shifted - single.powi(3)).abs() < 1e-12);
    }

    #[test]
    fn limits_the_zoom_of_one_pinch_event() {
        let factor = |delta: f32| pinch_zoom_factor(delta).unwrap_or(f64::NAN);
        assert!((factor(0.5) - 1.5).abs() < 1e-12);
        assert!((factor(-0.25) - 0.75).abs() < 1e-12);
        assert!((factor(-1.0) - 0.5).abs() < 1e-12);
        assert!((factor(-5.0) - 0.5).abs() < 1e-12);
        assert!((factor(10.0) - 2.0).abs() < 1e-12);
        for delta in [0.0, f32::NAN, f32::INFINITY] {
            assert_eq!(pinch_zoom_factor(delta), None);
        }
    }
}
