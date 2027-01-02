//! The totals of the mods of an item: the trade site adds up similar mods in its pseudo stats,
//! such as the total life, which also counts the life of the strength.

mod poe1;
mod poe2;

use pob_core::Game;

use super::super::matching::StatIndex;
use super::filter::{FilterTarget, PriceFilter};
use super::mods::FoundMod;

/// A total, which is a pseudo stat of the trade site.
#[derive(Debug)]
pub(super) struct Total {
    /// The ID of the pseudo stat.
    pub(super) id: &'static str,
    /// The name for the user.
    pub(super) text: &'static str,
    /// Whether pobrs selects the total.
    pub(super) selected: bool,
    pub(super) parts: Parts,
    /// Whether the total needs the first part: strength alone is not a life mod.
    pub(super) needs_first: bool,
}

/// The parts of a total: the pattern of each trade stat, and how much one point of it adds.
type Parts = &'static [(&'static str, f64)];

/// The total life with `parts`, of which the first is the life itself.
const fn life(parts: Parts) -> Total {
    Total {
        id: "pseudo.pseudo_total_life",
        text: "Total life",
        selected: true,
        parts,
        needs_first: true,
    }
}

/// The total mana with `parts`, of which the first is the mana itself.
const fn mana(parts: Parts) -> Total {
    Total {
        id: "pseudo.pseudo_total_mana",
        text: "Total mana",
        selected: false,
        parts,
        needs_first: true,
    }
}

const ELEMENTAL_RESISTANCE: Total = Total {
    id: "pseudo.pseudo_total_elemental_resistance",
    text: "Total elemental resistance",
    selected: true,
    parts: &[
        ("#% to fire resistance", 1.0),
        ("#% to cold resistance", 1.0),
        ("#% to lightning resistance", 1.0),
        ("#% to fire and cold resistances", 2.0),
        ("#% to fire and lightning resistances", 2.0),
        ("#% to cold and lightning resistances", 2.0),
        ("#% to all elemental resistances", 3.0),
        ("#% to fire and chaos resistances", 1.0),
        ("#% to cold and chaos resistances", 1.0),
        ("#% to lightning and chaos resistances", 1.0),
    ],
    needs_first: false,
};

const CHAOS_RESISTANCE: Total = Total {
    id: "pseudo.pseudo_total_chaos_resistance",
    text: "Total chaos resistance",
    selected: true,
    parts: &[
        ("#% to chaos resistance", 1.0),
        ("#% to fire and chaos resistances", 1.0),
        ("#% to cold and chaos resistances", 1.0),
        ("#% to lightning and chaos resistances", 1.0),
    ],
    needs_first: false,
};

const STRENGTH: Total = Total {
    id: "pseudo.pseudo_total_strength",
    text: "Total strength",
    selected: true,
    parts: &[
        ("# to strength", 1.0),
        ("# to strength and dexterity", 1.0),
        ("# to strength and intelligence", 1.0),
        ("# to all attributes", 1.0),
    ],
    needs_first: false,
};

const DEXTERITY: Total = Total {
    id: "pseudo.pseudo_total_dexterity",
    text: "Total dexterity",
    selected: true,
    parts: &[
        ("# to dexterity", 1.0),
        ("# to strength and dexterity", 1.0),
        ("# to dexterity and intelligence", 1.0),
        ("# to all attributes", 1.0),
    ],
    needs_first: false,
};

const INTELLIGENCE: Total = Total {
    id: "pseudo.pseudo_total_intelligence",
    text: "Total intelligence",
    selected: true,
    parts: &[
        ("# to intelligence", 1.0),
        ("# to strength and intelligence", 1.0),
        ("# to dexterity and intelligence", 1.0),
        ("# to all attributes", 1.0),
    ],
    needs_first: false,
};

/// The energy shield of an item that has no energy shield of its own, such as a ring.
const ENERGY_SHIELD: Total = Total {
    id: "pseudo.pseudo_total_energy_shield",
    text: "Total energy shield",
    selected: false,
    parts: &[("# to maximum energy shield", 1.0)],
    needs_first: false,
};

/// The totals of `game` in the order of the popup.
pub(super) const fn totals(game: Game) -> &'static [Total] {
    match game {
        Game::Poe1 => &poe1::TOTALS,
        Game::Poe2 => &poe2::TOTALS,
    }
}

/// Moves the mods that are parts of a total out of `mods`, and returns the filters of the totals.
pub(super) fn take_totals(
    game: Game,
    mods: &mut Vec<FoundMod>,
    index: &StatIndex,
) -> Vec<PriceFilter> {
    let mut filters = Vec::new();
    let mut used = Vec::new();
    for total in totals(game) {
        let has = |pattern: &str| mods.iter().any(|found| found.stat.pattern == pattern);
        let parts = total.parts.iter().map(|(pattern, _)| *pattern);
        let is_there = if total.needs_first {
            total.parts.first().is_some_and(|(pattern, _)| has(pattern))
        } else {
            parts.clone().any(has)
        };
        if !is_there {
            continue;
        }
        let sum: f64 = total
            .parts
            .iter()
            .flat_map(|(pattern, factor)| {
                let of_part = mods
                    .iter()
                    .filter(move |found| found.stat.pattern == *pattern);
                of_part.map(move |found| signed_value(found) * factor)
            })
            .sum();
        // The site shows whole numbers: half a point of life of an odd strength is no life.
        let sum = sum.floor();
        let target = FilterTarget::Stats {
            ids: vec![total.id.to_owned()],
            invert: false,
        };
        let on = total.selected && sum > 0.0;
        let filter = PriceFilter::as_good_as(total.text, on, sum, false, target)
            .covering(covered_stats(total, index));
        filters.push(filter);
        used.extend(parts);
    }
    mods.retain(|found| !used.contains(&found.stat.pattern.as_str()));
    filters
}

/// The trade stat keys without their type prefix (such as `stat_3299347043`) for each part of
/// `total`.
fn covered_stats(total: &Total, index: &StatIndex) -> Vec<String> {
    let mut covered = Vec::new();
    for (part, _) in total.parts {
        let line = part.replace('#', "1");
        for kind in ["explicit", "implicit", "rune"] {
            let Some(found) = index.find(&[kind], &line) else {
                continue;
            };
            for id in found.ids {
                let suffix = id.split_once('.').map_or(id.as_str(), |(_, rest)| rest);
                if !covered.iter().any(|known| known == suffix) {
                    covered.push(suffix.to_owned());
                }
            }
        }
    }
    covered
}

/// The value of a mod for its trade stat.
fn signed_value(found: &FoundMod) -> f64 {
    let value = found.stat.value.unwrap_or(0.0);
    if found.stat.invert { -value } else { value }
}
