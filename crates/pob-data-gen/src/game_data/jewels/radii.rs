//! The jewel radii of the passive tree and the lookups of their sizes.

use pob_core::Game;
use serde::{Deserialize, Serialize};

use crate::game_data::GameDataBundle;

/// One jewel radius in upstream `data.jewelRadii` order, in tree units: the full discs, a
/// `Variable` ring per size of the client table `PassiveJewelRadii`, then the increased discs.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct JewelRadiusDef {
    /// Upstream radius label, such as `Small`, `Medium`, `Large`, `Very Large`, `Variable`, or
    /// `Increased Small`.
    pub label: String,
    /// The client name of the size, such as `Very Large` or `Medium-Small`. Item text names a
    /// ring by it (`Only affects Passives in Medium-Small Ring`).
    pub size: String,
    /// Inner distance from the socket, with `PassiveTreeJewelDistanceMultiplier` applied.
    pub inner: f64,
    /// Outer distance from the socket, with `PassiveTreeJewelDistanceMultiplier` applied.
    pub outer: f64,
    /// Upstream `col` of the radius preview ring, as `#rrggbb`.
    pub color: String,
    /// Upstream `increased`: the percent of increased radius of an upgraded Time-Lost jewel disc,
    /// from the client passive that upgrades the jewels. `None` for the other radii. The radius
    /// preview of a socket shows these radii only for an upgraded jewel.
    #[serde(deserialize_with = "Option::deserialize")]
    pub increased_percent: Option<u32>,
}

impl JewelRadiusDef {
    /// Whether this is the disc of an upgraded Time-Lost jewel.
    #[must_use]
    pub const fn is_increased(&self) -> bool {
        self.increased_percent.is_some()
    }
}

impl GameDataBundle {
    /// The index in `jewel_radii` of the full disc of the size `label`, such as `Very Large`.
    /// Upstream item text and modifiers name these discs by label.
    #[must_use]
    pub fn jewel_disc_index(&self, label: &str) -> Option<usize> {
        self.jewel_radii.iter().position(|radius| {
            !radius.is_increased()
                && radius.label != VARIABLE
                && radius.label.eq_ignore_ascii_case(label)
        })
    }

    /// The index in `jewel_radii` of the ring of the size `size`, such as `Medium-Small`, as in
    /// `Only affects Passives in Medium-Small Ring`.
    #[must_use]
    pub fn jewel_ring_index(&self, size: &str) -> Option<usize> {
        self.jewel_radii
            .iter()
            .position(|radius| radius.label == VARIABLE && radius.size.eq_ignore_ascii_case(size))
    }

    /// The index in `jewel_radii` of the increased disc of the disc at `index`.
    #[must_use]
    pub fn increased_jewel_disc_index(&self, index: usize) -> Option<usize> {
        let disc = self.jewel_radii.get(index)?;
        if disc.is_increased() || disc.label == VARIABLE {
            return None;
        }
        self.jewel_radii
            .iter()
            .position(|radius| radius.is_increased() && radius.size == disc.size)
    }
}

/// The label of the rings.
const VARIABLE: &str = "Variable";

/// Checks that a bundle has valid exported jewel radii.
pub(in crate::game_data) fn check_jewel_radii(
    game: Game,
    radii: &[JewelRadiusDef],
) -> Result<(), String> {
    if radii.is_empty() {
        return Err(format!("{game} data has no jewel_radii"));
    }
    for (index, radius) in radii.iter().enumerate() {
        if radius.size.is_empty()
            || !radius.inner.is_finite()
            || !radius.outer.is_finite()
            || radius.inner < 0.0
            || radius.outer <= 0.0
            || radius.inner > radius.outer
            || !crate::game_data::is_hex_color(&radius.color)
        {
            return Err(format!("invalid jewel_radii[{index}]"));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use pob_core::Game;

    use crate::game_data::GameDataBundle;

    fn bundle(game: Game) -> Result<GameDataBundle, serde_json::Error> {
        let tables = serde_json::json!({"game": game, "upstream_commit": "t"});
        serde_json::from_value(pob_fixtures::complete_game_data(tables))
    }

    #[test]
    fn sizes_find_their_discs_and_rings() -> Result<(), serde_json::Error> {
        let poe2 = bundle(Game::Poe2)?;
        assert_eq!(poe2.jewel_disc_index("very large"), Some(3));
        assert_eq!(poe2.jewel_disc_index("Massive"), None);
        assert_eq!(poe2.jewel_ring_index("medium-small"), Some(6));
        assert_eq!(poe2.jewel_ring_index("Massive"), Some(11));
        assert_eq!(poe2.increased_jewel_disc_index(1), Some(13));
        // Rings and increased discs have no increased disc.
        assert_eq!(poe2.increased_jewel_disc_index(4), None);
        assert_eq!(poe2.increased_jewel_disc_index(13), None);
        let poe1 = bundle(Game::Poe1)?;
        assert_eq!(poe1.jewel_disc_index("Massive"), Some(4));
        assert_eq!(poe1.jewel_ring_index("small"), Some(5));
        assert_eq!(poe1.increased_jewel_disc_index(0), None);
        Ok(())
    }
}
