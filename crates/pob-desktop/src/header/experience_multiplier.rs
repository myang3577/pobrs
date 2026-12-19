//! Experience multiplier tooltip for the header character level control (`Modules/Build.lua`).

use std::fmt::Write as _;

const MAX_AREA_LEVEL: u32 = 87;
const PENALTY_FREE_AREA_LEVEL: u32 = 70;
const AREA_PENALTY_MULTIPLIER: f64 = 0.06;
const FIRST_MAP_LEVEL: u32 = 68;
const MAP_TIER_OFFSET: u32 = 67;
const HIGH_LEVEL_START: u32 = 95;
const HIGH_LEVEL_BASE: u32 = 94;
const HIGH_LEVEL_PENALTIES: [f64; 5] = [0.935, 0.885, 0.813, 0.7175, 0.6];
const MIN_DISPLAYED_MULTIPLIER: f64 = 0.01;
const PERCENT_SCALE: f64 = 100.0;

fn effective_monster_level(area_level: u32) -> f64 {
    if area_level <= PENALTY_FREE_AREA_LEVEL {
        return f64::from(area_level);
    }
    let count = f64::from(area_level - PENALTY_FREE_AREA_LEVEL);
    let triangular = count * (count + 1.0) / 2.0;
    f64::from(area_level) - triangular * AREA_PENALTY_MULTIPLIER
}

fn high_level_penalty(player_level: u32) -> f64 {
    if player_level < HIGH_LEVEL_START {
        return 1.0;
    }
    let over = player_level - HIGH_LEVEL_BASE;
    let index = usize::try_from(over.saturating_sub(1)).unwrap_or(usize::MAX);
    let penalty = HIGH_LEVEL_PENALTIES.get(index).copied().unwrap_or(0.0);
    (1.0 / (1.0 + 0.1 * f64::from(over))) * penalty
}

/// Experience multiplier for `player_level` in an area of `area_level`.
#[must_use]
pub fn experience_multiplier(player_level: u32, area_level: u32) -> f64 {
    let safe_zone = f64::from(3 + player_level / 16);
    let diff = (f64::from(player_level) - effective_monster_level(area_level)).abs() - safe_zone;
    let mut mult = 1.0;
    if diff > 0.0 {
        let base = f64::from(player_level + 5);
        mult = (base / (base + diff.powf(2.5))).powf(1.5);
    }
    mult * high_level_penalty(player_level)
}

/// Tooltip text for the header level input: `"Experience multiplier:"` followed by each area level
/// (and map tier from 68) with > 1% XP.
#[must_use]
pub fn experience_multiplier_tooltip(player_level: u32) -> String {
    let mut out = String::from("Experience multiplier:");
    for area_level in 1..=MAX_AREA_LEVEL {
        let mult = experience_multiplier(player_level, area_level);
        if mult > MIN_DISPLAYED_MULTIPLIER {
            let percent = mult * PERCENT_SCALE;
            let percent = pob_format::localize_number(&format!("{percent:.1}"));
            if area_level >= FIRST_MAP_LEVEL {
                let tier = area_level - MAP_TIER_OFFSET;
                let _ = write!(out, "\n{area_level} (Tier {tier}): {percent}%");
            } else {
                let _ = write!(out, "\n{area_level}: {percent}%");
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::{experience_multiplier, experience_multiplier_tooltip};

    #[test]
    fn full_xp_within_safe_zone() {
        assert!((experience_multiplier(50, 50) - 1.0).abs() < 1e-9);
        assert!((experience_multiplier(50, 56) - 1.0).abs() < 1e-9);
    }

    #[test]
    fn tooltip_formats_map_tiers() {
        let tip = experience_multiplier_tooltip(90);
        assert!(tip.starts_with("Experience multiplier:"));
        assert!(tip.contains("68 (Tier 1):"));
        assert!(tip.contains("83 (Tier 16):"));
    }
}
