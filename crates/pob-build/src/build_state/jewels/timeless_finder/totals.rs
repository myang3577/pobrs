//! Hybrid filters of all additions to one stat: `Total Strength`, `Total Dexterity`, and
//! `Total Devotion` (`totalMods` and `totalModIDs` of `FindTimelessJewel` in `TreeTab.lua`).

use pob_data_gen::game_data::TimelessSmallPassives;

use super::types::TimelessModOption;

/// A hybrid filter of the additions of one jewel type to one stat.
pub(super) struct TotalStat {
    jewel_type: u8,
    /// Filter id, for example `total_devotion`.
    pub(super) id: &'static str,
    /// Name of the stat, for example `Devotion`.
    stat: &'static str,
    /// The Legion additions to the stat. The filter replaces them in the searchable list.
    members: [&'static str; 3],
    /// Stat points of a notable that gets the addition.
    per_notable: f64,
    /// Stat points of an attribute passive.
    per_attribute: f64,
    /// Stat points of another small passive.
    per_other: f64,
}

/// Militant Faith, whose protected notables count their Devotion.
pub(super) const MILITANT_FAITH: u8 = 4;

/// Weight of the Devotion that protected notables keep: low, so that the desired stats decide the
/// order (`nodeWeight = 0.1`).
pub(super) const PROTECTED_DEVOTION_WEIGHT: f64 = 0.1;

const TOTALS: [TotalStat; 3] = [
    TotalStat {
        jewel_type: 2,
        id: "total_strength",
        stat: "Strength",
        members: [
            "karui_notable_add_strength",
            "karui_attribute_strength",
            "karui_small_strength",
        ],
        per_notable: 20.0,
        per_attribute: 2.0,
        per_other: 4.0,
    },
    TotalStat {
        jewel_type: 3,
        id: "total_dexterity",
        stat: "Dexterity",
        members: [
            "maraketh_notable_add_dexterity",
            "maraketh_attribute_dex",
            "maraketh_small_dex",
        ],
        per_notable: 20.0,
        per_attribute: 2.0,
        per_other: 4.0,
    },
    TotalStat {
        jewel_type: MILITANT_FAITH,
        id: "total_devotion",
        stat: "Devotion",
        members: [
            "templar_notable_devotion",
            "templar_devotion_node",
            "templar_small_devotion",
        ],
        per_notable: 5.0,
        per_attribute: 10.0,
        per_other: 5.0,
    },
];

/// The hybrid filter of `jewel_type`, if it has one.
pub(super) fn total_stat(jewel_type: u8) -> Option<&'static TotalStat> {
    TOTALS.iter().find(|total| total.jewel_type == jewel_type)
}

impl TotalStat {
    /// The searchable entry of the filter, first in the list as upstream.
    pub(super) fn option(&self) -> TimelessModOption {
        TimelessModOption {
            id: self.id.to_owned(),
            name: format!("Total {}", self.stat),
            stat_lines: vec![format!(
                "This is a hybrid node containing all additions to {}",
                self.stat
            )],
            is_replacement: false,
            has_one_weight: false,
        }
    }

    /// Whether the Legion passive `id` adds to the stat.
    pub(super) fn has_member(&self, id: &str) -> bool {
        self.members.contains(&id)
    }

    /// Score of `notables` notables that get the addition, and of the small passives: `weight`
    /// for each stat point. Every seed adds the same points to the small passives.
    pub(super) fn score(&self, weight: f64, notables: usize, smalls: TimelessSmallPassives) -> f64 {
        #[expect(
            clippy::cast_precision_loss,
            reason = "a jewel radius has far fewer than 2^52 passives"
        )]
        let points = self.per_notable * notables as f64
            + self.per_attribute * smalls.attribute as f64
            + self.per_other * smalls.other as f64;
        weight * points
    }
}
