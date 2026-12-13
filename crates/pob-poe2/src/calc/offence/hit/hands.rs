//! Outputs of each weapon of an attack (upstream `output.MainHand` and `output.OffHand`). The
//! other stages write the rest of the table of each pass with [`pass_tables`].

use super::super::extra::{HitTimingInput, has_no_use_time, has_normal_speed, hit_timing};
use super::super::hands::HandResult;
use super::super::mechanics::ReloadStats;
use super::super::outputs::record_base_damage;
use super::stats::HitStatsInput;
use crate::calc::output::CalcOutput;

/// Records the speed and hit stats of each weapon of an attack, after all other stats of the hit.
pub(in crate::calc::offence) fn record(inp: &HitStatsInput<'_>, out: &mut CalcOutput) {
    if !inp.is_attack {
        return;
    }
    for (prefix, hand) in inp.pass_tables() {
        record_speed(inp, prefix, hand, out);
        record_weapon(inp, prefix, hand, out);
    }
}

/// The output table of each pass with the pass: the output of a spell, or the table of each weapon
/// of an attack (`passList`).
pub(in crate::calc::offence) fn pass_tables(
    is_attack: bool,
    shield: bool,
    passes: &[HandResult],
) -> impl Iterator<Item = (&'static str, &HandResult)> {
    let count = if is_attack { passes.len() } else { 1 };
    output_prefixes(is_attack, shield)
        .into_iter()
        .zip(passes)
        .take(count)
}

pub(in crate::calc::offence) fn output_prefixes(
    is_attack: bool,
    shield: bool,
) -> [&'static str; 2] {
    if !is_attack {
        ["", ""]
    } else if shield {
        ["OffHand.", "OffHand."]
    } else {
        ["MainHand.", "OffHand."]
    }
}

/// Writes the reload of a crossbow in the output table `prefix` (`CalcOffence.lua:3170-3185`).
pub(in crate::calc::offence) fn record_reload(
    out: &mut CalcOutput,
    prefix: &str,
    reload: &ReloadStats,
) {
    for (name, value) in [
        ("FiringRate", reload.firing_rate),
        ("BoltCount", reload.bolt_count),
        ("EffectiveBoltCount", reload.effective_bolt_count),
        ("TotalFiringTime", reload.total_firing_time),
        ("ReloadRate", reload.reload_rate),
        ("ReloadTime", reload.reload_time),
        ("EffectiveReloadTime", reload.effective_reload_time),
        ("ChanceToNotConsumeAmmo", reload.chance_no_consume),
        ("ChanceToReloadInstantly", reload.chance_instant),
    ] {
        out.set(&format!("{prefix}{name}"), value);
    }
}

/// Speed of one weapon pass (`CalcOffence.lua:2998-3305`). Only the normal speed branch writes
/// the repeats, the cast rate, the cooldown, and the reload in the table of the weapon.
fn record_speed(inp: &HitStatsInput<'_>, prefix: &str, hand: &HandResult, out: &mut CalcOutput) {
    let set = |out: &mut CalcOutput, name: &str, value: f64| {
        out.set(&format!("{prefix}{name}"), value);
    };
    let (setup, skill) = (inp.setup, inp.skill);
    if let Some(hits) = setup.data.get("averageBurstHits") {
        set(out, "AverageBurstHits", *hits);
    }
    if let Some(uncapped) = hand.uncapped_acc_hit {
        set(out, "AccuracyHitChanceUncapped", uncapped);
    }
    let time = if hand.speed > 0.0 {
        1.0 / hand.speed
    } else {
        0.0
    };
    set(out, "Speed", hand.speed);
    set(out, "Time", time);
    if has_normal_speed(skill, setup) {
        record_normal_speed(inp, prefix, hand, out);
    } else if !has_no_use_time(skill, setup) && is_triggered_at_a_rate(inp) {
        set(out, "TriggerTime", time);
    }
    // The pass has the timing of a spell. Upstream times an attack again after it combines the
    // hands (`CalcOffence.lua:3285-3300`).
    let input = HitTimingInput {
        is_attack: false,
        ..hand.timing_input
    };
    if let Some(timing) = hit_timing(setup, &input) {
        set(out, "HitSpeed", timing.speed);
        set(out, "HitTime", timing.time);
    }
}

/// The outputs of the normal speed branch of a weapon pass (`CalcOffence.lua:3040-3180`).
fn record_normal_speed(
    inp: &HitStatsInput<'_>,
    prefix: &str,
    hand: &HandResult,
    out: &mut CalcOutput,
) {
    let set = |out: &mut CalcOutput, name: &str, value: f64| {
        out.set(&format!("{prefix}{name}"), value);
    };
    let setup = inp.setup;
    let repeats = out.number("Repeats").unwrap_or(1.0);
    set(out, "Repeats", repeats);
    set(out, "CastRate", hand.cast_rate);
    if let Some(multiplier) = setup.data.get("channelTimeMultiplier") {
        let min_time = setup.data.get("minChannelTime").copied().unwrap_or(0.0);
        set(
            out,
            "ChannelTime",
            (multiplier / hand.cast_rate).max(min_time),
        );
        set(out, "ChannelSpeed", hand.cast_rate);
    }
    if setup.skill_flags.contains("totem")
        && let Some(action_speed) = out.number("TotemActionSpeed")
    {
        set(out, "TotemActionSpeed", action_speed);
    }
    if let Some(cooldown) = hand.cooldown {
        set(out, "Cooldown", cooldown);
    }
    if let Some(reload) = &hand.reload {
        record_reload(out, prefix, reload);
    }
}

/// Whether a trigger time or rate gives the speed of the skill (`CalcOffence.lua:3008-3022`).
fn is_triggered_at_a_rate(inp: &HitStatsInput<'_>) -> bool {
    let flag = |name: &str| inp.setup.data.get(name).is_some_and(|v| *v != 0.0);
    let fixed = flag("timeOverride") || flag("fixedCastTime");
    !fixed && flag("triggered") && (flag("triggerTime") || flag("triggerRate"))
}

/// Accuracy, crit, and damage of one weapon pass.
fn record_weapon(inp: &HitStatsInput<'_>, prefix: &str, hand: &HandResult, out: &mut CalcOutput) {
    let accuracy = inp.db.combine(&["Accuracy"], &hand.cfg).floor().max(0.0);
    let crit = hand.crit_chance / 100.0;
    // Upstream computes each pass's TotalDPS with the combined hit rate (`CalcOffence.lua:4812`).
    let hit_speed = inp.comb.hit_speed.unwrap_or(inp.comb.speed);
    let total_dps = hand.average_damage * hit_speed * hand.dps_multiplier;
    for (stat, value) in [
        ("Accuracy", accuracy),
        ("AccuracyHitChance", hand.acc_hit_chance),
        ("AverageDamage", hand.average_damage),
        ("AverageHit", hand.average_hit),
        ("CritChance", hand.crit_chance),
        ("CritEffect", 1.0 + crit * (hand.crit_multiplier - 1.0)),
        ("CritMultiplier", hand.crit_multiplier),
        ("HitChance", hand.hit_chance),
        ("TotalDPS", total_dps),
        ("enemyBlockChance", hand.enemy_block),
    ] {
        out.set(&format!("{prefix}{stat}"), value);
    }
    record_base_damage(out, prefix, &hand.base_dmg, &hand.summed_dmg);
    for stat in ["ImpaleChance", "ImpaleModifier", "ImpaleStoredDamage"] {
        if let Some(value) = out.number(stat) {
            out.set(&format!("{prefix}{stat}"), value);
        }
    }
}
