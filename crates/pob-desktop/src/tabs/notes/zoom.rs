//! Zoom of the notes text, as upstream `EditControl:ZoomText`.

/// Text height of the notes of upstream `NotesTab`.
pub(super) const DEFAULT_SIZE: f32 = 16.;
const MIN_SIZE: f32 = 10.;
const MAX_SIZE: f32 = 100.;
const STEP: f32 = 1.;

/// A zoom key or wheel step.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Zoom {
    In,
    Out,
    Reset,
}

/// The text height after a zoom.
pub(super) fn zoomed(size: f32, zoom: Zoom) -> f32 {
    match zoom {
        Zoom::Reset => DEFAULT_SIZE,
        Zoom::In => (size + STEP).clamp(MIN_SIZE, MAX_SIZE),
        Zoom::Out => (size - STEP).clamp(MIN_SIZE, MAX_SIZE),
    }
}

#[cfg(test)]
mod tests {
    use super::{DEFAULT_SIZE, Zoom, zoomed};

    #[test]
    fn zooms_in_steps_between_the_limits_of_upstream() {
        assert!((zoomed(DEFAULT_SIZE, Zoom::In) - 17.).abs() < f32::EPSILON);
        assert!((zoomed(18., Zoom::Reset) - DEFAULT_SIZE).abs() < f32::EPSILON);
        let mut size = DEFAULT_SIZE;
        for _ in 0..10 {
            size = zoomed(size, Zoom::Out);
        }
        assert!((size - 10.).abs() < f32::EPSILON);
        assert!((zoomed(100., Zoom::In) - 100.).abs() < f32::EPSILON);
    }
}
