//! The scaling of damage in player versus player combat, which both games share.

use pob_core::breakdown::pvp::{PvpGroup, PvpScaling};
use serde::Deserialize;

/// The entries `PvpNonElemental1`, `PvpNonElemental2`, `PvpElemental1`, and `PvpElemental2` of
/// upstream `data.misc`.
#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
pub struct PvpConstants {
    /// Exponent of the damage scaling for physical and chaos damage.
    #[serde(rename = "PvpNonElemental1")]
    pub non_elemental_exponent: f64,
    /// Divisor of the damage scaling for physical and chaos damage.
    #[serde(rename = "PvpNonElemental2")]
    pub non_elemental_divisor: f64,
    /// Exponent of the damage scaling for elemental damage.
    #[serde(rename = "PvpElemental1")]
    pub elemental_exponent: f64,
    /// Divisor of the damage scaling for elemental damage.
    #[serde(rename = "PvpElemental2")]
    pub elemental_divisor: f64,
}

impl PvpConstants {
    /// The scaling of a hit with these constants.
    #[must_use]
    pub fn scaling(&self) -> PvpScaling {
        let group = |exponent, divisor| PvpGroup { exponent, divisor };
        PvpScaling {
            non_elemental: group(self.non_elemental_exponent, self.non_elemental_divisor),
            elemental: group(self.elemental_exponent, self.elemental_divisor),
        }
    }
}
