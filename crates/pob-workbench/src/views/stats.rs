//! Finite and non-finite values in calculation views.

use std::collections::BTreeMap;

use serde::Serialize;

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

/// The kind of a stat value that is not finite.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum NonFiniteKind {
    /// Positive infinity.
    #[serde(rename = "inf")]
    Inf,
    /// Negative infinity.
    #[serde(rename = "-inf")]
    NegInf,
    /// Not a number.
    #[serde(rename = "nan")]
    Nan,
}

impl NonFiniteKind {
    /// The kind of `value`, or `None` when it is finite.
    fn of(value: f64) -> Option<Self> {
        if value.is_nan() {
            Some(Self::Nan)
        } else if value == f64::INFINITY {
            Some(Self::Inf)
        } else if value == f64::NEG_INFINITY {
            Some(Self::NegInf)
        } else {
            None
        }
    }
}

/// Separates finite values from infinities and `NaN` so all stats retain their meaning.
pub(crate) fn split_stats(
    stats: BTreeMap<String, f64>,
) -> (BTreeMap<String, f64>, BTreeMap<String, NonFiniteKind>) {
    let mut finite = BTreeMap::new();
    let mut non_finite = BTreeMap::new();
    for (name, value) in stats {
        match NonFiniteKind::of(value) {
            Some(kind) => {
                non_finite.insert(name, kind);
            }
            None => {
                finite.insert(name, value);
            }
        }
    }
    (finite, non_finite)
}
