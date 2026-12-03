//! `CullPercent` and `CullMultiplier` (`CalcOffence.lua:3344`).

use pob_core::mod_db::{EvalConfig, ModStore};

use super::timing;
use crate::calc::output::Poe1CalcOutput;

/// Highest cull percent that keeps `CullMultiplier` finite.
const MAX_CULL_PERCENT: f64 = 99.99;

/// Sets `CullPercent` and returns `CullMultiplier` (`CalcOffence.lua:3344`).
pub(super) fn multiplier(db: &dyn ModStore, cfg: &EvalConfig, out: &mut Poe1CalcOutput) -> f64 {
    let hit_rate =
        out.stat("HitChance") / 100.0 * timing::hit_rate(out) * timing::dps_multiplier(db, cfg);
    let mut critical = db.max_val(&["CriticalCullPercent"], cfg).unwrap_or(0.0);
    if critical > 0.0 {
        // Clamp so a crit chance above 100% cannot make the power base negative.
        let crit_chance = (out.stat("CritChance") / 100.0).clamp(0.0, 1.0);
        critical = critical.min(critical * (1.0 - (1.0 - crit_chance).powf(hit_rate)));
    }
    let regular = db.max_val(&["CullPercent"], cfg).unwrap_or(0.0);
    // Cap below 100% so the multiplier stays finite (a 100% cull would divide by zero).
    let percent = critical.max(regular).clamp(0.0, MAX_CULL_PERCENT);
    let multiplier = 100.0 / (100.0 - percent);
    out.set("CullPercent", percent);
    out.set("CullMultiplier", multiplier);
    multiplier
}

#[cfg(test)]
mod tests {
    use pob_core::mod_db::{Mod, ModDB, ModType};

    use super::*;

    fn output(crit_chance: f64) -> Poe1CalcOutput {
        let mut out = Poe1CalcOutput::default();
        out.set("HitChance", 100.0);
        out.set("Speed", 1.0);
        out.set("CritChance", crit_chance);
        out
    }

    fn multiplier_with(name: &str, value: f64, crit_chance: f64) -> f64 {
        let mut db = ModDB::new();
        db.add_mod(Mod::number(name, ModType::Max, value));
        multiplier(&db, &EvalConfig::default(), &mut output(crit_chance))
    }

    #[test]
    fn regular_cull_raises_the_multiplier() {
        let value = multiplier_with("CullPercent", 20.0, 0.0);
        assert!((value - 1.25).abs() < 1e-9);
    }

    #[test]
    fn full_cull_stays_finite() {
        assert!(multiplier_with("CullPercent", 100.0, 0.0).is_finite());
        assert!(multiplier_with("CullPercent", 150.0, 0.0).is_finite());
    }

    #[test]
    fn crit_chance_above_one_hundred_is_clamped() {
        let capped = multiplier_with("CriticalCullPercent", 20.0, 100.0);
        let over = multiplier_with("CriticalCullPercent", 20.0, 250.0);
        assert!(over.is_finite() && over > 0.0);
        assert!((capped - over).abs() < 1e-9);
    }

    #[test]
    fn hit_speed_replaces_speed_in_the_critical_cull_rate() {
        let mut db = ModDB::new();
        db.add_mod(Mod::number("CriticalCullPercent", ModType::Max, 20.0));
        let mut out = output(50.0);
        out.set("HitSpeed", 4.0);
        let with_hit_speed = multiplier(&db, &EvalConfig::default(), &mut out);
        let with_speed = multiplier_with("CriticalCullPercent", 20.0, 50.0);
        assert!(with_hit_speed > with_speed);
    }
}
