//! The leech breakdowns, in a calculation of the Calcs tab.

use pob_core::breakdown::Breakdowns;

use super::super::stats::HitStatsInput;
use super::combine::CombinedLeech;
use super::hand::{HandLeech, type_rows};
use super::{FinalLeech, RESOURCES, enemy_resistance, enemy_resistance_mod, modifier};
use crate::calc::breakdown::calcs::offense::leech::{
    DualWield, LeechBase, LeechOutputs, LeechRecovery, LeechRolls, LeechSkill, base, recovery,
};
use crate::calc::offense::HandResult;
use crate::calc::output::CalcOutput;

/// Writes the leech breakdowns of the passes and of the skill.
pub(super) fn write(
    inp: &HitStatsInput<'_>,
    out: &mut CalcOutput,
    hands: &[[HandLeech; 3]],
    (combined, leech): (&[CombinedLeech; 3], &[FinalLeech; 3]),
) {
    let number = |out: &CalcOutput, name: &str| out.number(name).unwrap_or(0.0);
    let outputs: Vec<LeechOutputs> = RESOURCES
        .iter()
        .zip(combined.iter().zip(leech))
        .map(|(resource, (c, l))| LeechOutputs {
            instant_proportion: c.instant_proportion,
            duration: c.duration,
            amount_instant: l.instant_amount,
            amount_total: l.total_amount,
            amount_per_hit: l.per_hit,
            rate_instant: l.instant_rate,
            rate_over_time: l.over_time_rate,
            rate_total: l.total_rate,
            recovery_rate_mod: out
                .number(&format!("{resource}RecoveryRateMod"))
                .unwrap_or(1.0),
            on_hit: number(out, &format!("{resource}OnHit")),
            on_hit_rate: number(out, &format!("{resource}OnHitRate")),
        })
        .collect();
    let Some(b) = out.breakdown() else {
        return;
    };
    for (index, (hand, leech)) in inp.passes.iter().zip(hands).enumerate() {
        hand_bases(b, inp, index, hand, leech);
    }
    let cfg = &inp.passes[0].cfg;
    let skill = LeechSkill {
        hit_rate: inp.comb.hit_chance / 100.0
            * inp.comb.hit_speed.unwrap_or(inp.comb.speed)
            * inp.comb.dps_multiplier,
        enemy_resistance: enemy_resistance(inp),
        enemy_level: inp.env.enemy_level,
        base_duration: inp.env.misc.leech_base_duration,
        cap: inp.env.misc.leech_dmg_cap,
        show_average: inp.show_average.skill,
    };
    for (slot, resource) in RESOURCES.iter().enumerate() {
        let amount_mod = modifier(inp, &format!("{resource}LeechAmount"), cfg).max(0.0);
        let scale = amount_mod * enemy_resistance_mod(inp);
        let c = &combined[slot];
        let over_time_scaled = c.active_amount * scale;
        let dual_wield = dual_wield(inp, hands, slot);
        let data = LeechRecovery {
            amount_mod,
            raw_amount: c.active_amount,
            average_base: c.average,
            over_time_scaled,
            over_time_amount: over_time_scaled * (1.0 - c.instant_proportion),
            instant_per_hit: leech[slot].instant_amount,
            instances: c.active_instances,
            dual_wield,
            hands: hand_amounts(
                hands,
                slot,
                inp.show_average.skill
                    && matches!(dual_wield, Some(DualWield::AlternatingNonOverlap)),
            ),
            hand_averages: (
                hands.first().map_or(0.0, |h| h[slot].average),
                hands.get(1).map_or(0.0, |h| h[slot].average),
            ),
        };
        let speed_mod = modifier(inp, &format!("{resource}LeechRate"), cfg);
        recovery(b, &skill, resource, (&outputs[slot], &data), speed_mod);
    }
}

/// The strongest instance and the instances of each hand.
fn hand_amounts(
    hands: &[[HandLeech; 3]],
    slot: usize,
    alternating_single_hit: bool,
) -> ((f64, f64), (f64, f64)) {
    let share = if alternating_single_hit { 0.5 } else { 1.0 };
    let amount = |hand: Option<&[HandLeech; 3]>| {
        hand.map_or((0.0, 0.0), |hand| {
            (
                hand[slot].active.amount,
                hand[slot].active.instances * share,
            )
        })
    };
    (amount(hands.first()), amount(hands.get(1)))
}

/// How the weapons of an attack with both weapons combine their leech.
fn dual_wield(inp: &HitStatsInput<'_>, hands: &[[HandLeech; 3]], slot: usize) -> Option<DualWield> {
    let [main, off] = hands else {
        return None;
    };
    if !inp.is_attack {
        return None;
    }
    if inp.combines_hits {
        let cap = inp.env.misc.leech_dmg_cap;
        let (main_hit, off_hit) = (inp.passes[0].average_hit, inp.passes[1].average_hit);
        let capped = main_hit + off_hit > cap && main_hit > 0.0 && off_hit > 0.0;
        return Some(DualWield::Combined { capped });
    }
    if inp
        .setup
        .data
        .get("doubleHitsWhenDualWielding")
        .is_some_and(|value| *value != 0.0)
    {
        return Some(DualWield::DoubleHits);
    }
    let instances = main[slot].active.instances + off[slot].active.instances;
    Some(
        if instances > 0.0 && (instances < 1.0 || inp.show_average.skill) {
            DualWield::AlternatingNonOverlap
        } else {
            DualWield::Alternating
        },
    )
}

/// `breakdown[res.."LeechBase"]` and `breakdown[res.."LeechBaseCrit"]` of a pass.
fn hand_bases(
    b: &mut Breakdowns,
    inp: &HitStatsInput<'_>,
    index: usize,
    hand: &HandResult,
    leech: &[HandLeech; 3],
) {
    let shield = inp.setup.skill_flags.contains("shieldAttack");
    let prefix = match (inp.is_attack, shield || index == 1) {
        (false, _) => "",
        (true, true) => "OffHand.",
        (true, false) => "MainHand.",
    };
    let hits = &hand.hits;
    let total_max: f64 = (0..5).map(|i| hits.mitigated_hit(i).max).sum();
    let crit_max: f64 = (0..5).map(|i| hits.mitigated_crit(i).max).sum();
    let max_hit = if hand.crit_chance > 0.0 {
        total_max.max(crit_max)
    } else {
        total_max
    };
    for (slot, resource) in RESOURCES.iter().enumerate() {
        let Some(parts) = leech_base(inp, hand, &leech[slot], max_hit, slot) else {
            continue;
        };
        let (main, crit) = base(&parts);
        b.set_breakdown(format!("{prefix}{resource}LeechBase"), main);
        if let Some(crit) = crit {
            b.set_breakdown(format!("{prefix}{resource}LeechBaseCrit"), crit);
        }
    }
}

/// The values of the base leech of one resource of a pass, when it leeches.
fn leech_base(
    inp: &HitStatsInput<'_>,
    hand: &HandResult,
    l: &HandLeech,
    max_hit: f64,
    slot: usize,
) -> Option<LeechBase> {
    let crit_chance = hand.crit_chance / 100.0;
    let base_range = base_range(l, crit_chance);
    if base_range.1 <= 0.0 {
        return None;
    }
    let active = l.active;
    let hit_instances = if l.hit.max > 0.0 {
        active.instances
    } else {
        0.0
    };
    let rolls = (active.instances > 0.0).then_some(LeechRolls {
        instances: (active.crit_instances, hit_instances),
        amounts: active.amounts,
        factors: active.factors,
    });
    Some(LeechBase {
        crit_chance,
        hit: (l.hit.min, l.hit.max, l.hit.average),
        crit: (l.crit.min, l.crit.max, l.crit.average),
        duration: l.duration,
        hit_rate: l.hit_rate,
        instances: l.instances,
        active_instances: active.instances,
        crit_active_chance: active.crit_chance,
        instant_proportion: l.instant_proportion,
        effective: if l.instant_proportion >= 1.0 {
            l.average
        } else {
            active.amount
        },
        base: base_range,
        max_hit,
        cap: inp.env.misc.leech_dmg_cap,
        show_average: inp.show_average.hands,
        rolls,
        rows: [
            type_rows(inp, hand, false, slot),
            type_rows(inp, hand, true, slot),
        ],
    })
}

/// The least and most base leech of a hand (`LeechBaseMin` and `LeechBaseMax`).
pub(super) fn base_range(leech: &HandLeech, crit_chance: f64) -> (f64, f64) {
    let (hit, crit) = (leech.hit, leech.crit);
    if crit_chance >= 1.0 || hit.max <= 0.0 && crit.max > 0.0 {
        (crit.min, crit.max)
    } else if crit_chance <= 0.0 {
        (hit.min, hit.max)
    } else {
        (hit.min.min(crit.min), hit.max.max(crit.max))
    }
}
