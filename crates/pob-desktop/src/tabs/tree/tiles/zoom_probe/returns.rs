//! Zooms out and back by real input, and how often the return finds the grid of its start.

use pob_tree_model::camera::Camera;

use super::super::grid::TileGrid;
use super::{CENTER, DEVICE};
use crate::tabs::tree::canvas::view::ZOOM_STEP;
use crate::tabs::tree::interaction::zoom::wheel_zoom_factor;

/// A real zoom input: its name, the zoom-out factor, and the zoom-in factor of the reverse input.
pub(super) type RoundTrip = (&'static str, f64, f64);

/// A zoom key, and one wheel event of 24, 120, and 240 pixels.
pub(super) fn round_trips() -> [RoundTrip; 4] {
    let wheel = |name, delta| {
        (
            name,
            wheel_zoom_factor(delta, false),
            wheel_zoom_factor(-delta, false),
        )
    };
    [
        ("zoom key", ZOOM_STEP.powi(-1), ZOOM_STEP.powi(1)),
        wheel("wheel 24 px", 24.0),
        wheel("wheel 120 px", 120.0),
        wheel("wheel 240 px", 240.0),
    ]
}

/// Start scales spread evenly in log scale over the zoom range of a tree.
const STARTS: usize = 10_000;

/// For `trip`, the starts whose return has the same scale bits, and the starts whose return
/// matches the grid of the start.
fn returns(trip: RoundTrip) -> (usize, usize) {
    let (_, out, back) = trip;
    let (mut same_bits, mut matching) = (0, 0);
    for index in 0..STARTS {
        #[expect(clippy::cast_precision_loss, reason = "a few thousand starts")]
        let share = index as f64 / STARTS as f64;
        let start = Camera {
            scale: 0.02 * 50_f64.powf(share),
            offset: CENTER,
        };
        let end = start.zoom_at(out, CENTER).zoom_at(back, CENTER);
        let grid = |scale| TileGrid {
            scale,
            device: DEVICE,
        };
        same_bits += usize::from(end.scale.to_bits() == start.scale.to_bits());
        matching += usize::from(grid(end.scale).matches(grid(start.scale)));
    }
    (same_bits, matching)
}

#[expect(clippy::print_stderr, reason = "the probe reports its measurements")]
pub(super) fn report() {
    for trip in round_trips() {
        let (same_bits, matching) = returns(trip);
        eprintln!(
            "{} out and back | same scale bits {same_bits}/{STARTS} | matching grid {matching}/{STARTS}",
            trip.0
        );
    }
}

#[test]
fn a_zoom_out_and_back_by_real_input_returns_to_the_grid_of_its_start() {
    for trip in round_trips() {
        assert_eq!(returns(trip).1, STARTS, "{}", trip.0);
    }
}
