//! Trauma stacks that a skill can sustain (`CalcOffence.lua`, "Calculates the max number of
//! trauma stacks you can sustain").

use pob_core::mod_db::{EvalConfig, Mod, ModDB, ModStore, ModType};

use crate::calc::modlib::modifier;
use crate::calc::output::Poe1CalcOutput;

/// Rates that decide how many stacks a skill can sustain.
pub(in crate::calc::offense) struct TraumaRates {
    pub(in crate::calc::offense) base_time: f64,
    pub(in crate::calc::offense) action_speed: f64,
    pub(in crate::calc::offense) repeats: f64,
    pub(in crate::calc::offense) tick_rate: f64,
    /// The skill attacks with both weapons, so each weapon adds half of the stacks.
    pub(in crate::calc::offense) dual_wield: bool,
}

/// Adds the Trauma stacks of a skill that gains Trauma, unless the config sets them.
pub(in crate::calc::offense) fn apply(
    db: &mut ModDB<'_>,
    cfg: &EvalConfig,
    rates: &TraumaRates,
    out: &mut Poe1CalcOutput,
) {
    if !db.flag(&["HasTrauma"], cfg) {
        return;
    }
    let stacks = sustainable(db, cfg, rates, out.stat("HitChance") / 100.0);
    let stacks = if rates.dual_wield {
        stacks / 2.0
    } else {
        stacks
    };
    let add = |db: &mut ModDB<'_>, name: &str, value: f64| {
        db.add_mod(Mod::number(name, ModType::Base, value).with_source("Sustainable Trauma"));
    };
    add(db, "Multiplier:SustainableTraumaStacks", stacks);
    let total = db.sum(ModType::Base, &["Multiplier:SustainableTraumaStacks"], cfg);
    if db.sum(ModType::Base, &["Multiplier:TraumaStacks"], cfg) == 0.0 {
        add(db, "Multiplier:TraumaStacks", total);
    }
    out.set("SustainableTrauma", total);
}

fn sustainable(db: &ModDB<'_>, cfg: &EvalConfig, rates: &TraumaRates, hit_chance: f64) -> f64 {
    let sum = |name: &str| db.sum(ModType::Base, &[name], cfg);
    let duration = sum("TraumaDuration") * modifier(db, cfg, &["Duration"]);
    let per_attack = 1.0 + sum("ExtraTrauma").min(100.0) / 100.0;
    let speed_per_stack = db.sum(ModType::Inc, &["SpeedPerTrauma"], cfg);
    // The configured stacks already add attack speed, so remove it again.
    let inc =
        db.sum(ModType::Inc, &["Speed"], cfg) - speed_per_stack * sum("Multiplier:TraumaStacks");
    let rate = rates.action_speed * db.more(&["Speed"], cfg) / rates.base_time;
    let rate_cap = rates.tick_rate * rates.repeats;
    let inc_cap = (rate_cap / rate - (1.0 + inc / 100.0)) * 100.0;
    let gain = per_attack * hit_chance * rate / rates.repeats;
    let stacks = gain * (1.0 + inc / 100.0) / (1.0 / duration - gain * speed_per_stack / 100.0);
    if stacks < 0.0 || speed_per_stack * stacks > inc_cap {
        return per_attack * hit_chance * rate_cap / rates.repeats * duration;
    }
    stacks
}

#[cfg(test)]
mod tests {
    use super::{EvalConfig, Mod, ModDB, ModStore, ModType, Poe1CalcOutput, TraumaRates, apply};

    /// Sustainable Trauma of an attack that gains Trauma for `duration` seconds.
    fn trauma(duration: f64, dual_wield: bool) -> f64 {
        let mut db = ModDB::new();
        db.add_mod(Mod::flag("HasTrauma"));
        db.add_mod(Mod::number("TraumaDuration", ModType::Base, duration));
        let rates = TraumaRates {
            base_time: 1.0 / 1.275,
            action_speed: 1.0,
            repeats: 1.0,
            tick_rate: 30.0,
            dual_wield,
        };
        let mut out = Poe1CalcOutput::default();
        out.set("HitChance", 23.0);
        apply(&mut db, &EvalConfig::default(), &rates, &mut out);
        let stacks = db.sum(
            ModType::Base,
            &["Multiplier:TraumaStacks"],
            &EvalConfig::default(),
        );
        assert_eq!(stacks, out.stat("SustainableTrauma"));
        stacks
    }

    #[test]
    fn trauma_stacks_are_the_hits_in_the_trauma_duration() {
        // Upstream gives 1.349 for Boneshatter at 1.275 attacks per second and 23% hit chance.
        assert!((trauma(4.6, false) - 1.349).abs() < 1e-3);
        assert!((trauma(4.6, true) - 1.349 / 2.0).abs() < 1e-3);
    }
}
