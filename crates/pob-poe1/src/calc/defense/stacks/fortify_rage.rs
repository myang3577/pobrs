//! Fortification and Rage (`CalcPerform.lua`).

use pob_core::mod_db::{Mod, ModFlags, ModStore, ModType};

use super::super::cfg;
use crate::calc::modlib::modifier;
use crate::calc::output::Poe1CalcOutput;
use crate::calc::setup::Env;

/// Evaluates Rage stacks, effects, and loss (`CalcPerform.lua:930-950`).
fn calc_rage(env: &mut Env<'_>, out: &mut Poe1CalcOutput) {
    let c = cfg();
    let can_rage = env.db.flag(&["Condition:CanGainRage"], &c)
        || env.db.sum(ModType::Base, &["RageRegen"], &c) > 0.0;
    if !can_rage {
        return;
    }
    let max_stacks = (env.db.sum(ModType::Base, &["MaximumRage"], &c)
        * env.db.more(&["MaximumRage"], &c))
    .floor()
    .max(0.0);
    let min_stacks = env
        .db
        .sum(ModType::Base, &["MinimumRage"], &c)
        .min(max_stacks);
    let rage_config = env.db.get_multiplier("RageStack", &c);
    let floor_min = if min_stacks > 0.0 { min_stacks } else { 0.0 };
    let stacks = rage_config.min(max_stacks).max(floor_min);
    let rage_effect = (stacks * modifier(&env.db, &c, &["RageEffect"])).floor();
    out.set("RageEffect", rage_effect);
    out.set("Rage", stacks);
    out.set("MaximumRage", max_stacks);
    env.db.add_mod(
        Mod::number("Multiplier:RageEffect", ModType::Base, rage_effect).with_source("Base"),
    );
    env.db
        .add_mod(Mod::number("Multiplier:Rage", ModType::Base, stacks).with_source("Base"));
    let dmg_flag = if env.db.flag(&["Condition:RageSpellDamage"], &c) {
        ModFlags::SPELL
    } else {
        ModFlags::ATTACK
    };
    env.db.add_mod(
        Mod::number("Damage", ModType::More, rage_effect)
            .with_flags(dmg_flag)
            .with_source("Rage"),
    );
    if (stacks - max_stacks).abs() < f64::EPSILON {
        env.db.add_mod(Mod::flag("Condition:HaveMaximumRage"));
    }
    out.set(
        "InherentRageLossDelay",
        env.constants.character.rage_loss_delay_ms / 1000.0
            + env.db.sum(ModType::Base, &["InherentRageLossDelay"], &c),
    );
    let loss = if env.db.flag(&["InherentRageLossIsPrevented"], &c) {
        0.0
    } else {
        10.0 * (1.0 + env.db.sum(ModType::Inc, &["InherentRageLoss"], &c) / 100.0)
    };
    out.set("InherentRageLoss", loss);
}

/// Evaluates Fortification stacks, duration, and hit mitigation (`CalcPerform.lua:668-697`).
fn calc_fortification(env: &mut Env<'_>, out: &mut Poe1CalcOutput) {
    let c = cfg();
    let has_fortify =
        env.db.flag(&["Fortified"], &c) || env.db.get_multiplier("Fortification", &c) > 0.0;
    let min_fort = env.db.sum(ModType::Base, &["MinimumFortification"], &c);
    let allied = env
        .party_member
        .shared_stat("PartyMemberFortifyEqualToYours", "FortificationStacks")
        .unwrap_or_default();
    let forced = min_fort > 0.0 || allied > 0.0;
    if forced {
        env.db.state.set_condition("Fortified", true);
    }
    if !has_fortify && !forced && !env.db.get_condition("Fortified", &c) {
        return;
    }
    let max_stacks = env
        .db
        .override_val(&["MaximumFortification"], &c)
        .and_then(|v| v.as_number())
        .unwrap_or_else(|| env.db.sum(ModType::Base, &["MaximumFortification"], &c))
        .max(allied.max(0.0));
    let min_stacks = if env.db.flag(&["Condition:HaveMaxFortification"], &c) {
        max_stacks
    } else {
        min_fort
    }
    .min(max_stacks);
    let default_stacks = if has_fortify || allied > 0.0 {
        max_stacks
    } else {
        min_stacks
    };
    let stacks = env
        .db
        .override_val(&["FortificationStacks"], &c)
        .and_then(|v| v.as_number())
        .unwrap_or(default_stacks)
        .min(max_stacks);
    let (dur_inc, dur_override) = crate::calc::offense::main_skill_fortify_duration(env);
    let dur_base = dur_override.unwrap_or(env.constants.misc.fortify_base_duration);
    let removable = stacks - min_stacks;
    env.db.state.set_stat("RemovableFortification", removable);
    out.set("MaximumFortification", max_stacks);
    out.set("MinimumFortification", min_stacks);
    out.set("RemovableFortification", stacks - min_stacks);
    // `FortificationStacksOver20` keeps its upstream name.
    let base_max = env.constants.character.base_max_fortification;
    let over_20 = (stacks - base_max).max(0.0).min(max_stacks - base_max);
    for (name, value) in [
        ("FortificationStacks", stacks),
        ("FortificationStacksOver20", over_20),
    ] {
        out.set(name, value);
        env.db.state.set_stat(name, value);
    }
    out.set("FortifyDuration", dur_base * (1.0 + dur_inc / 100.0));
    if env.db.flag(&["Condition:NoFortificationMitigation"], &c) {
        // Upstream shows the number as text.
        out.text
            .insert("FortificationEffect".to_owned(), "0".to_owned());
    } else {
        out.set("FortificationEffect", stacks);
        env.db.add_mod(
            Mod::number(
                "DamageTakenWhenHit",
                ModType::More,
                stacks * env.constants.character.fortification_hit_damage_taken,
            )
            .with_source("Fortification"),
        );
    }
    if stacks >= max_stacks {
        env.db
            .add_mod(Mod::flag("Condition:HaveMaximumFortification"));
    }
    let prev_buffs = env
        .db
        .state
        .multipliers
        .get("BuffOnSelf")
        .copied()
        .unwrap_or(0.0);
    env.db.state.set_multiplier("BuffOnSelf", prev_buffs + 1.0);
}

/// Applies Fortification and Rage once before offense and EHP calculations.
pub(in crate::calc::defense) fn fortify_and_rage(env: &mut Env<'_>, out: &mut Poe1CalcOutput) {
    calc_fortification(env, out);
    calc_rage(env, out);
}
