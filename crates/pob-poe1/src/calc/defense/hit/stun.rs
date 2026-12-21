//! Stun threshold, the chance to avoid stun, stun duration, and the chance to be stunned
//! (`CalcDefence.lua:2175-2266`).

use pob_core::breakdown::defense;
use pob_core::breakdown::lua_format::num;
use pob_core::mod_db::{ModStore, ModType};

use super::super::ehp_keys::base_sum;
use super::super::{cfg, flag};
use crate::calc::breakdown::calcs::defense::stun;
use crate::calc::output::Poe1CalcOutput;
use crate::calc::setup::Env;

/// The base of the stun threshold, its source, and the increase of the threshold.
fn stun_threshold(env: &Env<'_>, out: &Poe1CalcOutput) -> (f64, String, f64) {
    let es = out.stat("EnergyShield");
    let (mut base, mut source) = if flag(env, "StunThresholdBasedOnEnergyShieldInsteadOfLife") {
        let mult = base_sum(env, &["StunThresholdEnergyShieldPercent"]);
        (
            es * mult / 100.0,
            format!("{}% of Energy Shield", num(mult)),
        )
    } else if flag(env, "StunThresholdBasedOnManaInsteadOfLife") {
        let mult = base_sum(env, &["StunThresholdManaPercent"]);
        (
            out.stat("Mana") * mult / 100.0,
            format!("{}% of Mana", num(mult)),
        )
    } else if flag(env, "ChaosInoculation") {
        (
            base_sum(env, &["Life"]),
            "Life before Chaos Inoculation".to_owned(),
        )
    } else {
        (out.stat("Life"), "Life".to_owned())
    };
    if flag(env, "AddESToStunThreshold") {
        let mult = base_sum(env, &["ESToStunThresholdPercent"]);
        base += es * mult / 100.0;
        source = format!("{source} and {}% of Energy Shield", num(mult));
    }
    let scale = 1.0 + env.db.sum(ModType::Inc, &["StunThreshold"], &cfg()) / 100.0;
    (base, source, scale)
}

fn stun_durations(env: &Env<'_>, out: &mut Poe1CalcOutput) {
    let inc = |names: &[&str]| 1.0 + env.db.sum(ModType::Inc, names, &cfg()) / 100.0;
    let base = env.constants.misc.stun_base_duration;
    let tick = env.constants.misc.server_tick_rate;
    let duration = inc(&["StunDuration"]);
    // A recovery of -100% or less never ends the stun, which is infinite and so not set.
    let rounded = |divisor: f64| {
        if divisor <= 0.0 {
            f64::INFINITY
        } else {
            (base * duration / divisor * tick).ceil() / tick
        }
    };
    let (stun_recovery, block_recovery) = (
        inc(&["StunRecovery"]),
        inc(&["StunRecovery", "BlockRecovery"]),
    );
    let (stun, block) = (rounded(stun_recovery), rounded(block_recovery));
    out.set("StunDuration", stun);
    out.set("BlockDuration", block);
    if let Some(b) = out.breakdown() {
        let times = stun::Durations {
            base,
            duration,
            stun_recovery,
            block_recovery,
            stun,
            block,
        };
        stun::durations(b, Some(&times));
    }
}

/// Sets the stun stats. It needs `totalTakenHit` and `PhysicalTakenHit`.
pub(super) fn record_stun(env: &Env<'_>, out: &mut Poe1CalcOutput) {
    let (base, source, scale) = stun_threshold(env, out);
    let threshold = base * scale;
    if let Some(b) = out.breakdown() {
        stun::threshold(b, (base, &source), (scale, threshold));
    }
    let mut not_avoid = if flag(env, "StunImmune") {
        0.0
    } else {
        100.0 - base_sum(env, &["AvoidStun"]).min(100.0)
    };
    if out.stat("EnergyShield") > out.stat("totalTakenHit")
        && !flag(env, "EnergyShieldProtectsMana")
    {
        not_avoid *= 0.5;
    }
    out.set("StunThreshold", threshold);
    out.set("StunAvoidChance", 100.0 - not_avoid);
    if 100.0 - not_avoid >= 100.0 {
        out.set("StunDuration", 0.0);
        out.set("BlockDuration", 0.0);
        if let Some(b) = out.breakdown() {
            stun::durations(b, None);
        }
    } else {
        stun_durations(env, out);
    }
    out.set(
        "InterruptStunAvoidChance",
        base_sum(env, &["AvoidInterruptStun"]).min(100.0),
    );
    self_stun_chance(env, out, threshold, not_avoid);
}

/// Sets `SelfStunChance`: the chance that the hit of the enemy stuns.
fn self_stun_chance(env: &Env<'_>, out: &mut Poe1CalcOutput, threshold: f64, not_avoid: f64) {
    let misc = &env.constants.misc;
    let not_melee = misc.stun_not_melee_damage_mult;
    let mut damage = out.stat("totalTakenHit") + out.stat("PhysicalTakenHit") * 0.25;
    match env.enemy.damage_type.as_str() {
        "Average" => damage *= not_melee,
        _ => damage *= (1.0 + not_melee * 3.0) / 4.0,
    }
    let base_chance = if damage <= 0.0 {
        0.0
    } else if threshold <= 0.0 {
        100.0
    } else {
        (misc.stun_base_mult * damage / threshold).min(100.0)
    };
    let chance = if base_chance > misc.min_stun_chance_needed {
        base_chance
    } else {
        0.0
    };
    out.set("SelfStunChance", chance * not_avoid / 100.0);
    if let Some(b) = out.breakdown() {
        let lines = defense::SelfStun {
            base_mult: misc.stun_base_mult,
            damage,
            threshold,
            base_chance,
            min_chance: misc.min_stun_chance_needed,
            stuns_at_min: false,
            not_avoid,
            chance: chance * not_avoid / 100.0,
        };
        defense::self_stun(b, &lines);
    }
}
