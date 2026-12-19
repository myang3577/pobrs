//! Rules of support gems: Momentum, Unleash, repeats, Point Blank, and Far Shot.

use super::SkillFunc;
use crate::calc::breakdown::calcs::offense::skill_stats as breakdown;
use crate::calc::modlib::modifier;
use pob_core::mod_db::{EvalConfig, Mod, ModFlags, ModStore, ModTag, ModType};

/// Cast speed that Unleash assumes between two casts.
const UNLEASH_CAST_RATE: f64 = 1.1;

/// Sets the average Momentum stacks, unless the config has a number (`CalcOffence.lua`,
/// "momentum stacks").
pub(super) fn momentum(func: &mut SkillFunc<'_, '_>) {
    if !func.flag("SupportedByMomentum") {
        return;
    }
    let most = func.base("MomentumStacksMax");
    let configured = func.base("Multiplier:MomentumStacks");
    let stacks = if most <= 0.0 {
        0.0
    } else if configured > 0.0 {
        configured.min(most)
    } else {
        f64::midpoint(most, func.base("MomentumStacksExtra")).min(most)
    };
    func.add(
        "Multiplier:MomentumStacks",
        ModType::Base,
        stacks - configured,
    );
}

/// Seals of Unleash: the spell repeats once for each seal.
pub(in super::super) fn unleash(func: &mut SkillFunc<'_, '_>) {
    let has_seals = func.flag("HasSeals")
        && func.skill.has_type("CanRapidFire")
        && !func.flag("NoRepeatBonuses");
    if !has_seals {
        return;
    }
    let faster = modifier(func.db, func.cfg, &["SealGainFrequency"]);
    let cooldown = func.base("SealGainFrequency") / faster;
    let seals = func.base("SealCount");
    func.out.set("SealCooldown", cooldown);
    func.out.set("SealMax", seals);
    // The repeats of another support are the burst of the skill instead.
    if func.out.stat("Repeats") <= 1.0 {
        func.out.set("AverageBurstHits", seals);
    }
    func.out.set("TimeMaxSeals", cooldown * seals);
    let frequency = (
        func.base("SealGainFrequency"),
        func.inc(&["SealGainFrequency"]),
    );
    let action_speed = func.out.stat("ActionSpeedMod");
    if let Some(b) = func.out.skill_breakdown() {
        breakdown::seal_gain_time(b, frequency, action_speed, cooldown);
    }
    if func.data_opt("hitTimeOverride").is_some() {
        return;
    }
    let penalty = modifier(func.db, func.cfg, &["SealRepeatPenalty"]);
    let cast_time = func.skill.skill.cast_time.unwrap_or(1.0);
    let rate = UNLEASH_CAST_RATE / cast_time
        * modifier(func.db, func.cfg, &["Speed"])
        * func.out.stat("ActionSpeedMod");
    if func.flag("UseMaxUnleash") {
        add_maximum_seal_mods(func, seals);
        func.set("dpsMultiplier", 1.0 + seals * penalty);
        func.set("hitTimeOverride", (cooldown * seals).max(rate));
    } else {
        func.set("dpsMultiplier", 1.0 + 1.0 / cooldown / rate * penalty);
    }
}

/// Modifiers for each seal of a spell that always uses all seals.
fn add_maximum_seal_mods(func: &mut SkillFunc<'_, '_>, seals: f64) {
    let global = EvalConfig::default();
    for (name, target, mod_type, scale) in [
        ("MaxSealCrit", "CritChance", ModType::Inc, 1.0),
        ("MaxSealDamage", "Damage", ModType::More, seals),
    ] {
        for entry in func.db.tabulate(Some(mod_type), &[name], &global) {
            let mut seal = entry.source_mod;
            target.clone_into(&mut seal.name);
            if let pob_core::mod_db::ModValue::Number(value) = &mut seal.value {
                *value *= scale;
                func.db.add_mod(seal);
            }
        }
    }
}

/// Repeats of a skill: a trap or mine throws each repeat, and the config can show only the last
/// repeat.
pub(super) fn repeats(func: &mut SkillFunc<'_, '_>) {
    let repeats = func.out.stat("Repeats");
    let mode = func.env.config.text("repeatMode").unwrap_or("AVERAGE");
    let thrown = func.skill.has_flag("trap") || func.skill.has_flag("mine");
    if repeats > 1.0 && mode != "NONE" && thrown {
        func.scale_dps(repeats);
    }
    if mode == "FINAL" || func.flag("OnlyFinalRepeat") {
        func.scale_dps(1.0 / repeats.max(1.0));
    }
}

/// Point Blank and Far Shot change the damage of projectile attacks with the distance.
pub(super) fn projectile_distance(func: &mut SkillFunc<'_, '_>) {
    if !func.skill.is_projectile() {
        return;
    }
    for (flag, more, ramp) in [
        (
            "PointBlank",
            30.0,
            [(10.0, 1.0), (35.0, 0.0), (120.0, -1.0)],
        ),
        ("FarShot", 100.0, [(10.0, -0.2), (25.0, 0.0), (70.0, 0.6)]),
    ] {
        if func.flag(flag) {
            func.db.add_mod(
                Mod::number("Damage", ModType::More, more)
                    .with_flags(ModFlags::ATTACK | ModFlags::PROJECTILE)
                    .with_source(flag)
                    .with_tag(ModTag::DistanceRamp {
                        ramp: ramp.to_vec(),
                    }),
            );
        }
    }
}
