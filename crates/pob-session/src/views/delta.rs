//! The direction of a stat change.

/// The direction of a stat change.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DeltaDirection {
    /// A gain.
    Positive,
    /// A loss.
    Negative,
    /// No change, or a change without a size.
    Neutral,
}
