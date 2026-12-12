//! Outputs of each weapon of an attack (upstream `output.MainHand` and `output.OffHand`).

use super::super::hands::HandResult;
use super::stats::HitStatsInput;
use crate::calc::damage::TYPES;
use crate::calc::output::CalcOutput;

/// Stats of a weapon that are the same for both weapons here.
const SHARED_STATS: &[&str] = &[
    "ImpaleChance",
    "ImpaleModifier",
    "ImpaleStoredDamage",
    "KnockbackChance",
    "KnockbackDistance",
];

/// Records the stats of each weapon of an attack, after all other stats of the hit.
pub(in crate::calc::offence) fn record(inp: &HitStatsInput<'_>, out: &mut CalcOutput) {
    if !inp.is_attack {
        return;
    }
    for (name, hand) in output_prefixes(true, inp.setup.skill_flags.contains("shieldAttack"))
        .into_iter()
        .zip(inp.passes)
    {
        record_weapon(inp, name, hand, out);
    }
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

pub(in crate::calc::offence) fn record_base_damage(
    out: &mut CalcOutput,
    prefix: &str,
    hand: &HandResult,
) {
    for (kind, (base, summed)) in TYPES
        .iter()
        .zip(hand.base_dmg.iter().zip(hand.summed_dmg.iter()))
    {
        out.set(&format!("{prefix}{kind}MinBase"), base.0);
        out.set(&format!("{prefix}{kind}MaxBase"), base.1);
        out.set(&format!("{prefix}{kind}SummedMinBase"), summed.0);
        out.set(&format!("{prefix}{kind}SummedMaxBase"), summed.1);
    }
}

fn record_weapon(inp: &HitStatsInput<'_>, name: &str, hand: &HandResult, out: &mut CalcOutput) {
    record_base_damage(out, name, hand);
    let accuracy = inp.db.combine(&["Accuracy"], &hand.cfg).floor().max(0.0);
    let crit = hand.crit_chance / 100.0;
    let mut total = (0.0, 0.0);
    for (index, kind) in TYPES.iter().enumerate() {
        let hit = hand.hits.mitigated_hit(index);
        out.set(&format!("{name}{kind}Min"), hit.min);
        out.set(&format!("{name}{kind}Max"), hit.max);
        if hit.max > 0.0 {
            out.set(
                &format!("{name}{kind}EffMult"),
                hand.hits.normal_mult[index],
            );
        }
        total = (total.0 + hit.min, total.1 + hit.max);
    }
    for (stat, value) in [
        ("Accuracy", accuracy),
        ("AccuracyHitChance", hand.acc_hit_chance),
        ("AverageDamage", hand.average_damage),
        ("AverageHit", hand.average_hit),
        ("CritChance", hand.crit_chance),
        ("CritEffect", 1.0 + crit * (hand.crit_multiplier - 1.0)),
        ("CritMultiplier", hand.crit_multiplier),
        ("HitChance", hand.hit_chance),
        ("Speed", hand.speed),
        ("TotalMin", total.0),
        ("TotalMax", total.1),
        ("enemyBlockChance", hand.enemy_block),
    ] {
        out.set(&format!("{name}{stat}"), value);
    }
    for stat in SHARED_STATS {
        if let Some(value) = out.number(stat) {
            out.set(&format!("{name}{stat}"), value);
        }
    }
    if let Some(bifurcates) = hand.crit_bifurcates {
        out.set(&format!("{name}CritBifurcates"), bifurcates);
    }
}
