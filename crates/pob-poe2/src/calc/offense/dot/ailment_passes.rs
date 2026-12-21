//! Ailment chances and damage of each attack hand or spell pass.

use super::super::HandResult;
use super::super::ailments::threshold::{IGNITE_THRESHOLD, threshold_ailment_chances};
use super::super::ailments::{
    AilmentEnv, BLEED_SPEC, DamagingAilmentOut, IGNITE_SPEC, POISON_SPEC, calc_damaging_ailment,
    flat_ailment_chances, resolve_dmg_type,
};
use super::super::skill_cfg::allows_ailment;
use crate::calc::output::CalcOutput;

#[derive(Default)]
pub(super) struct CollectedAilments {
    pub(super) best_bleed: Option<DamagingAilmentOut>,
    pub(super) best_poison: Option<DamagingAilmentOut>,
    pub(super) best_ignite: Option<DamagingAilmentOut>,
    pub(super) sum_bleed_dps: f64,
    pub(super) sum_poison_dps: f64,
    pub(super) sum_ignite_dps: f64,
    pub(super) bleed_hands: HandValues,
    pub(super) poison_hands: HandValues,
    pub(super) ignite_hands: HandValues,
    /// `PoisonDPSUnmitigated` of each hand.
    pub(super) unmitigated_poison: HandValues,
}

/// An ailment stat of each pass (`output.MainHand` and `output.OffHand` of an attack with both
/// weapons), with the `<Ailment>StacksMax` of the last pass.
#[derive(Debug, Default, Clone, Copy)]
pub(super) struct HandValues {
    hands: [Option<f64>; 2],
    stacks_max: f64,
}

impl HandValues {
    fn record(&mut self, index: usize, value: Option<f64>, stacks_max: f64) {
        self.stacks_max = stacks_max;
        if let (Some(slot), Some(value)) = (self.hands.get_mut(index), value) {
            *slot = Some(value);
        }
    }

    /// The share of the ailment stacks that use the stronger hand, when both hands have the stat.
    /// Upstream never sets `<Ailment>Stacks`, so the share is `1 / <Ailment>StacksMax`: none for
    /// the infinite stacks of Necrotic Poison.
    pub(super) fn stronger_share(&self) -> Option<f64> {
        matches!(self.hands, [Some(_), Some(_)]).then(|| self.stacks_max.recip().min(1.0))
    }

    /// `combineStat(stat, "CHANCE_AILMENT", ailment.."Stacks")` (`CalcOffence.lua:2866-2873`).
    pub(super) fn combined(&self) -> Option<f64> {
        match self.hands {
            [Some(main), Some(off)] => {
                let share = self.stronger_share()?;
                Some(main.max(off) * share + main.min(off) * (1.0 - share))
            }
            [main, off] => main.or(off),
        }
    }
}

fn keep_stronger(slot: &mut Option<DamagingAilmentOut>, candidate: DamagingAilmentOut) {
    if slot.as_ref().is_none_or(|b| candidate.dps > b.dps) {
        *slot = Some(candidate);
    }
}

/// Adds the ailment `name` of the pass `index`.
pub(super) fn record_ailment_result(
    acc: &mut CollectedAilments,
    (index, name): (usize, &str),
    res: DamagingAilmentOut,
    pass_div: f64,
) {
    let add_dps = if res.can_stack {
        res.dps / pass_div
    } else {
        0.0
    };
    // A pass has the damage of the ailment when its hits deal the damage that it scales with.
    let deals_damage = res.base_dps > 0.0;
    if name == "Poison" {
        let unmitigated = deals_damage.then_some(res.unmitigated_dps);
        acc.unmitigated_poison
            .record(index, unmitigated, res.stacks_max);
    }
    let (sum_slot, best_slot, hands) = match name {
        "Bleed" => (
            &mut acc.sum_bleed_dps,
            &mut acc.best_bleed,
            &mut acc.bleed_hands,
        ),
        "Poison" => (
            &mut acc.sum_poison_dps,
            &mut acc.best_poison,
            &mut acc.poison_hands,
        ),
        _ => (
            &mut acc.sum_ignite_dps,
            &mut acc.best_ignite,
            &mut acc.ignite_hands,
        ),
    };
    *sum_slot += add_dps;
    hands.record(index, deals_damage.then_some(res.dps), res.stacks_max);
    keep_stronger(best_slot, res);
}

/// The damaging ailments that one pass inflicts. Writes the ailment chances and damage of the hand
/// to `hand_output`.
pub(super) fn pass_ailments(
    ctx: &AilmentEnv<'_>,
    pass: &HandResult,
    mut hand_output: Option<(&mut CalcOutput, &str)>,
) -> Vec<(&'static str, DamagingAilmentOut)> {
    let pcfg = &pass.cfg;
    let flat = |ailment| {
        let hits = ctx.is_hit && allows_ailment(ctx.setup, pcfg, ailment);
        flat_ailment_chances(ctx.env, ctx.db, pcfg, ailment, hits)
    };
    let (b_hit, b_crit) = flat("Bleed");
    let (p_hit, p_crit) = flat("Poison");
    let (ignite_hit, ignite_crit) = threshold_ailment_chances(ctx, pass, &IGNITE_THRESHOLD);
    let can_deal_dot = !ctx.db.flag(&["DealNoDamageOverTime"], pcfg);
    let mut ailments = Vec::new();
    for (spec, oh, oc) in [
        (&BLEED_SPEC, b_hit, b_crit),
        (&POISON_SPEC, p_hit, p_crit),
        (&IGNITE_SPEC, ignite_hit, ignite_crit),
    ] {
        let result = can_deal_dot
            .then(|| resolve_dmg_type(ctx.db, pcfg, pass.hits.can_deal, spec))
            .flatten()
            .and_then(|index| calc_damaging_ailment(ctx, pass, spec, index, oh, oc));
        if let Some((out, prefix)) = hand_output.as_mut() {
            let on_hit = if ctx.ailment_mode_crit { 0.0 } else { oh };
            record_hand_ailment_chances(out, prefix, spec.name, (on_hit, oc), result.as_ref());
        }
        if let Some(res) = result {
            ailments.push((spec.name, res));
        }
    }
    ailments
}

fn record_hand_ailment_chances(
    out: &mut CalcOutput,
    prefix: &str,
    name: &str,
    (on_hit, on_crit): (f64, f64),
    result: Option<&DamagingAilmentOut>,
) {
    out.set(&format!("{prefix}{name}ChanceOnHit"), on_hit);
    out.set(&format!("{prefix}{name}ChanceOnCrit"), on_crit);
    let Some(result) = result else {
        return;
    };
    out.set(&format!("{prefix}{name}Chance"), result.chance);
    // The pass has the damage of the ailment when its hits deal the damage that it scales with
    // (`CalcOffence.lua:5754-5795`).
    if result.base_dps > 0.0 {
        out.set(&format!("{prefix}{name}DPS"), result.dps);
        if name == "Poison" {
            out.set(
                &format!("{prefix}PoisonDPSUnmitigated"),
                result.unmitigated_dps,
            );
        }
        if result.can_stack {
            out.set(&format!("{prefix}{name}Damage"), result.damage);
            out.set_unbounded(&format!("{prefix}{name}StacksMax"), result.stacks_max);
            out.set(&format!("{prefix}Total{name}DPS"), result.dps);
        }
    }
}
