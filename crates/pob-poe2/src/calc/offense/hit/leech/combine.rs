//! Combination of the leech of both hands (`CalcOffence.lua:5128-5206`).

use super::super::stats::HitStatsInput;
use super::hand::{Amount, HandLeech, active_leech};

fn has_flag(inp: &HitStatsInput<'_>, name: &str) -> bool {
    inp.setup.data.get(name).is_some_and(|v| *v != 0.0)
}

/// Leech of one resource with both hands combined, before the combined modifiers.
#[derive(Debug, Clone, Copy, Default)]
pub(super) struct CombinedLeech {
    pub average: f64,
    pub instant_proportion: f64,
    pub duration: f64,
    pub active_amount: f64,
    pub active_instances: f64,
}

/// Strongest leech instance when the two hands hit at the same time
/// (`calcPooledDualWieldLeech`).
fn pooled_amount(main: &HandLeech, off: &HandLeech, crit_chance: f64) -> f64 {
    let average = |a: Amount, b: Amount| Amount {
        min: f64::midpoint(a.min, b.min),
        max: f64::midpoint(a.max, b.max),
        average: f64::midpoint(a.average, b.average),
    };
    let instances = main.active.instances.max(1.0) + off.active.instances.max(1.0);
    active_leech(
        average(main.hit, off.hit),
        average(main.crit, off.crit),
        crit_chance,
        instances,
    )
    .amount
}

/// Combines the hands into one hit that uses the leech damage cap once.
fn combine_single_hit(
    inp: &HitStatsInput<'_>,
    main: &HandLeech,
    off: &HandLeech,
    combined: &mut CombinedLeech,
) {
    let cap = inp.env.misc.leech_dmg_cap;
    let (main_hit, off_hit) = (inp.passes[0].average_hit, inp.passes[1].average_hit);
    let (mut main_scale, mut off_scale) = (1.0, 1.0);
    if main_hit + off_hit > cap && main_hit > 0.0 && off_hit > 0.0 {
        let scale = cap / (main_hit + off_hit);
        main_scale = main_hit / main_hit.min(cap) * scale;
        off_scale = off_hit / off_hit.min(cap) * scale;
    }
    combined.active_amount = main.active.amount * main_scale + off.active.amount * off_scale;
    combined.average = main.average * main_scale + off.average * off_scale;
    combined.active_instances = main.active.instances.max(off.active.instances);
}

fn combine_double_hits(
    inp: &HitStatsInput<'_>,
    main: &HandLeech,
    off: &HandLeech,
    combined: &mut CombinedLeech,
) {
    let (a, b) = (main.active, off.active);
    let pooled = if a.amount > 0.0 && b.amount > 0.0 {
        let crit_chance = (inp.passes[0].crit_chance + inp.passes[1].crit_chance) / 200.0;
        pooled_amount(main, off, crit_chance)
    } else {
        0.0
    };
    combined.active_amount = a.amount.max(b.amount).max(pooled);
    combined.active_instances = a.instances.max(b.instances);
    if inp.show_average.skill {
        combined.average = main.average + off.average;
    }
}

fn combine_alternating(
    inp: &HitStatsInput<'_>,
    main: &HandLeech,
    off: &HandLeech,
    combined: &mut CombinedLeech,
) {
    let (a, b) = (main.active, off.active);
    let hand_share = if inp.show_average.skill { 0.5 } else { 1.0 };
    let instances = (a.instances + b.instances) * hand_share;
    combined.active_instances = instances;
    combined.active_amount = if instances > 0.0 && (instances < 1.0 || inp.show_average.skill) {
        // The instances of the hands do not overlap, so each recovers in turn.
        (a.amount * a.instances + b.amount * b.instances) * hand_share / instances
    } else {
        a.amount.max(b.amount)
    };
}

fn combine_hands(inp: &HitStatsInput<'_>, main: &HandLeech, off: &HandLeech) -> CombinedLeech {
    let mut combined = CombinedLeech {
        average: (main.average + off.average) / inp.hand_divisor(),
        instant_proportion: f64::midpoint(main.instant_proportion, off.instant_proportion),
        duration: main.duration,
        ..CombinedLeech::default()
    };
    if combined.instant_proportion < 1.0 && combined.duration <= 0.0 {
        combined.duration = off.duration;
    }
    if inp.combines_hits {
        combine_single_hit(inp, main, off, &mut combined);
    } else if has_flag(inp, "doubleHitsWhenDualWielding") {
        combine_double_hits(inp, main, off, &mut combined);
    } else {
        combine_alternating(inp, main, off, &mut combined);
    }
    combined
}

pub(super) fn combine(
    inp: &HitStatsInput<'_>,
    hands: &[[HandLeech; 3]],
    slot: usize,
) -> CombinedLeech {
    let main = &hands[0][slot];
    if let [_, off] = hands {
        return combine_hands(inp, main, &off[slot]);
    }
    CombinedLeech {
        average: main.average,
        instant_proportion: main.instant_proportion,
        duration: main.duration,
        active_amount: main.active.amount,
        active_instances: main.active.instances,
    }
}
