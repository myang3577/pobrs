//! Outputs that only skills of one kind have: curses, marks, warcries, Perfect Timing, hazards,
//! links, Remnants (`CalcOffence.lua:1715-1830`), and Parry.

use pob_core::mod_db::{EvalConfig, ModStore, ModType};

use super::super::skill_stats::primary_duration;
use super::warcry::warcry_cast_time;
use super::{ExtraOffenceInput, mod_mult_full};
use crate::calc::breakdown::calcs::offence::skill_kinds;
use crate::calc::buffs::chaos_gain_per_flame;
use crate::calc::output::CalcOutput;

/// Outputs of the gain from each Remnant. Each one has the name of the stat of its base value,
/// scales with the Remnant effect, and rounds down.
const REMNANT_GAINS: [&str; 4] = [
    "LifeGainPerRemnant",
    "ManaGainPerRemnant",
    "BreachFlameLifeLeech",
    "BreachFlameManaLeech",
];

/// Time before a curse takes effect, rounded up to the server tick.
fn record_curse(inp: &ExtraOffenceInput<'_>, cfg: &EvalConfig, out: &mut CalcOutput) {
    let factor = |name: &str| mod_mult_full(inp.db, cfg, &[name]);
    out.set("CurseEffectMod", factor("CurseEffect"));
    let base = inp.setup.data.get("curseDelay").copied().unwrap_or(0.0)
        + inp.db.sum(ModType::Base, &["CurseDelayBase"], cfg);
    out.set("CurseDelayBase", base);
    let (activation, delay_mod) = (factor("CurseActivation"), factor("CurseDelay"));
    let tick = inp.env.misc.server_tick_rate;
    let delay = (base / activation * delay_mod * tick).ceil() / tick;
    out.set("CurseDelay", delay);
    if let Some(b) = out.breakdown() {
        skill_kinds::modifiers(b, (inp.db, cfg), "CurseEffectMod", &["CurseEffect"]);
        skill_kinds::curse_delay(b, (base, delay), (delay_mod, activation));
    }
}

/// Cast time of a warcry, and its effect scaled by the part of the cooldown that it lasts.
fn record_warcry(inp: &ExtraOffenceInput<'_>, cfg: &EvalConfig, out: &mut CalcOutput) {
    let cooldown = inp.passes[0].skill_cooldown.unwrap_or(0.0);
    let always_active = inp
        .env
        .db
        .flag(&["Condition:WarcryMaxHit"], &EvalConfig::default());
    let uptime = if always_active {
        1.0
    } else {
        (primary_duration(inp.env, inp.db, inp.setup, cfg) / cooldown).min(1.0)
    };
    let effect = mod_mult_full(inp.db, cfg, &["WarcryEffect", "BuffEffect"]);
    out.set("WarcryEffectMod", effect * uptime);
    if let Some(b) = out.breakdown() {
        skill_kinds::warcry_effect(b, effect, uptime, always_active);
    }
}

fn record_remnants(inp: &ExtraOffenceInput<'_>, cfg: &EvalConfig, out: &mut CalcOutput) {
    let effect = mod_mult_full(inp.db, cfg, &["RemnantEffect"]);
    if let Some(b) = out.breakdown() {
        skill_kinds::modifiers(b, (inp.db, cfg), "RemnantEffectMod", &["RemnantEffect"]);
    }
    for stat in REMNANT_GAINS {
        let base = inp.db.sum(ModType::Base, &[stat], cfg);
        if base > 0.0 {
            out.set(stat, (base * effect).floor());
            if let Some(b) = out.breakdown() {
                skill_kinds::remnant_gain(b, stat, base, effect);
            }
        }
    }
    let base = inp.db.sum(ModType::Base, &["BreachFlameChaosGain"], cfg);
    if base > 0.0 {
        let gain = chaos_gain_per_flame(inp.db, cfg);
        out.set("ChaosGainPerFlame", gain);
        let doubled = inp.db.flag(&["BreachFlameEffectDoubled"], cfg)
            && !inp.db.flag(&["RemnantsAffectAllies"], cfg);
        if let Some(b) = out.breakdown() {
            skill_kinds::chaos_gain_per_flame(b, (base, effect), doubled, gain);
        }
    }
}

/// Duration and magnitude of the Parried debuff, and the range of the Parry
/// (`CalcOffence.lua:6653-6695`).
fn record_parry(inp: &ExtraOffenceInput<'_>, cfg: &EvalConfig, out: &mut CalcOutput) {
    let data = |key: &str| inp.setup.data.get(key).copied();
    let factor = |name: &str| mod_mult_full(inp.db, cfg, &[name]);
    let magnitude = factor("ParryDebuffMagnitude");
    if let Some(base) = data("parryDebuffBaseMagnitude")
        && (magnitude - 1.0).abs() > f64::EPSILON
    {
        out.set("ParryDebuffMagnitudeMod", magnitude);
        let inc = inp.db.sum(ModType::Inc, &["ParryDebuffMagnitude"], cfg);
        let more = inp.db.more(&["ParryDebuffMagnitude"], cfg) * factor("DebuffEffect");
        if let Some(b) = out.breakdown() {
            skill_kinds::parry_magnitude(b, (inc, more), magnitude, base);
        }
    }
    if let Some(duration) = data("parryDebuffDuration").filter(|duration| *duration > 0.0) {
        let expiration = mod_mult_full(&inp.env.enemy_db, cfg, &["BuffExpireFaster"])
            .max(inp.env.misc.buff_expiration_slow_cap);
        let modifier = factor("ParryDebuffDuration");
        let total = duration * modifier / expiration;
        out.set("ParryDebuffDuration", total);
        if let Some(b) = out.breakdown() {
            skill_kinds::parry_duration(b, (duration, modifier), 1.0 / expiration, total);
        }
    }
    let ranges = [
        ("parryRangeNonProj", "ParryRangeNonProj"),
        ("parryRangeProj", "ParryRangeProj"),
    ];
    if ranges.iter().any(|(key, _)| data(key).is_some()) {
        for (key, name) in ranges {
            let base = data(key).unwrap_or(0.0);
            out.set(name, base * factor(name));
            if base * factor(name) > 0.0
                && let Some(b) = out.breakdown()
            {
                skill_kinds::parry_range(b, name, base, factor(name));
            }
        }
    }
}

pub(super) fn record(inp: &ExtraOffenceInput<'_>, out: &mut CalcOutput) {
    let cfg = &inp.passes[0].cfg;
    let has_type = |name: &str| inp.setup.types.contains(name);
    if has_type("AppliesCurse") {
        record_curse(inp, cfg, out);
    }
    if has_type("Mark") {
        out.set("MarkEffectMod", mod_mult_full(inp.db, cfg, &["MarkEffect"]));
        if let Some(b) = out.breakdown() {
            skill_kinds::modifiers(b, (inp.db, cfg), "MarkEffectMod", &["MarkEffect"]);
        }
    }
    if has_type("PerfectTiming") {
        let base = inp.db.sum(ModType::Base, &["PerfectTimingBase"], cfg);
        let factor = mod_mult_full(inp.db, cfg, &["PerfectTiming"]);
        out.set("PerfectTiming", base * factor);
        if let Some(b) = out.breakdown() {
            skill_kinds::perfect_timing(b, base, factor);
        }
    }
    if has_type("Warcry") {
        record_warcry(inp, cfg, out);
    }
    if cfg.base_flags.contains("warcry") {
        let time = warcry_cast_time(
            inp.db,
            cfg,
            inp.setup,
            out.number("ActionSpeedMod").unwrap_or(1.0),
            inp.env.misc.server_tick_rate,
        );
        out.set("WarcryCastTime", time);
    }
    if has_type("Link") {
        let effect = mod_mult_full(inp.db, cfg, &["LinkEffect", "BuffEffect"]);
        out.set("LinkEffectMod", effect);
        if let Some(b) = out.breakdown() {
            let names = ["LinkEffect", "BuffEffect"];
            skill_kinds::modifiers(b, (inp.db, cfg), "LinkEffectMod", &names);
        }
    }
    if inp.db.flag(&["CanCreateHazards"], cfg) {
        let chance = inp.db.sum(ModType::Base, &["HazardRearmChance"], cfg);
        out.set("HazardRearmChance", chance.min(100.0));
    }
    if has_type("GeneratesRemnants") {
        record_remnants(inp, cfg, out);
    }
    record_parry(inp, cfg, out);
}
