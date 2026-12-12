//! Reduction of the pools by one hit (`calcs.reducePoolsByDamage`, `CalcDefence.lua:192-430`).

use super::state::PoolState;
use crate::calc::defence::pools::{DAMAGE_TYPES, PoolSpec, calc_life_hit_pool, is_elemental};

/// A loss that the breakdowns show: at least 1 (`tempDamage >= 1 and tempDamage or nil`).
fn shown(taken: f64) -> Option<f64> {
    (taken >= 1.0).then_some(taken)
}

struct DrainContext {
    mom_rem: [f64; 5],
    es_rem: [f64; 5],
    damages: [Option<f64>; 5],
}

fn mom_es_for_type(
    spec: &PoolSpec,
    state: &PoolState,
    life_pool: f64,
    mom_eff: f64,
    bypass: f64,
) -> (f64, f64) {
    let max_mom = if mom_eff < 1.0 && life_pool.is_finite() {
        life_pool / (1.0 - mom_eff) - life_pool
    } else {
        f64::INFINITY
    };
    let mom_pool = max_mom.min(state.mana);
    let life_plus_mom = life_pool + mom_pool;
    if spec.eb_protects_mana && bypass < 1.0 {
        let eb_limit = if life_plus_mom.is_finite() {
            life_plus_mom / (1.0 - (1.0 - bypass) * mom_eff) - life_plus_mom
        } else {
            f64::INFINITY
        };
        let es = (max_mom * (1.0 - bypass))
            .min(state.es)
            .min(eb_limit)
            .floor();
        let mom = (max_mom - es).min(mom_pool).floor();
        (mom, es)
    } else {
        let es = if bypass > 0.0 && life_plus_mom.is_finite() {
            (life_plus_mom / bypass - life_plus_mom).min(state.es)
        } else {
            state.es
        };
        (mom_pool.floor(), es.floor())
    }
}

fn init_mom_es_remaining(
    spec: &PoolSpec,
    state: &PoolState,
    damages: [Option<f64>; 5],
) -> DrainContext {
    let life_pool = calc_life_hit_pool(
        state.life,
        spec.life,
        spec.prevented_life_loss,
        spec.prevented_below_half,
    );
    let mut mom_rem = [0.0; 5];
    let mut es_rem = [0.0; 5];
    for (i, dmg) in damages.iter().enumerate() {
        if dmg.is_none() {
            continue;
        }
        let mom_eff = (spec.shared_mom + spec.typed_mom[i]).min(100.0) / 100.0;
        let bypass = spec.es_bypass[i] / 100.0;
        (mom_rem[i], es_rem[i]) = mom_es_for_type(spec, state, life_pool, mom_eff, bypass);
    }
    DrainContext {
        mom_rem,
        es_rem,
        damages,
    }
}

fn drain_buffers(
    i: usize,
    kind: &str,
    mut rem: f64,
    spec: &PoolSpec,
    state: &mut PoolState,
) -> f64 {
    let lost = &mut state.lost[i];
    if state.aegis_typed[i] > 0.0 {
        let taken = rem.min(state.aegis_typed[i]);
        state.aegis_typed[i] -= taken;
        rem -= taken;
        lost.aegis = shown(taken);
    }
    if is_elemental(kind) && state.aegis_ele > 0.0 {
        let taken = rem.min(state.aegis_ele);
        state.aegis_ele -= taken;
        rem -= taken;
        lost.shared_elemental_aegis = shown(taken);
    }
    if state.aegis_shared > 0.0 {
        let taken = rem.min(state.aegis_shared);
        state.aegis_shared -= taken;
        rem -= taken;
        lost.shared_aegis = shown(taken);
    }
    if state.guard_typed[i] > 0.0 {
        let taken = (rem * spec.typed_guard_rate[i] / 100.0).min(state.guard_typed[i]);
        state.guard_typed[i] = (state.guard_typed[i] - taken).floor();
        rem -= taken;
        lost.guard = shown(taken);
    }
    if state.guard_shared > 0.0 {
        let taken = (rem * spec.shared_guard_rate / 100.0).min(state.guard_shared);
        state.guard_shared = (state.guard_shared - taken).floor();
        rem -= taken;
        lost.shared_guard = shown(taken);
    }
    if state.ward > 0.0 {
        let mut taken = (rem * (1.0 - spec.ward_bypass / 100.0)).min(state.ward);
        state.ward -= taken;
        taken *= state.ward_active_chance;
        rem -= taken;
        lost.ward = shown(taken);
    }
    rem
}

fn prevented_life_can_take(life: f64, half: f64, prev: f64, prev_below: f64) -> (f64, f64) {
    let over_half = (life - half).max(0.0);
    let under_half = life.min(half).max(0.0);
    let pool_above = if over_half == 0.0 {
        0.0
    } else if prev >= 1.0 {
        f64::INFINITY
    } else {
        over_half / (1.0 - prev)
    };
    let pool_below = if under_half == 0.0 {
        0.0
    } else if prev >= 1.0 || prev_below >= 1.0 {
        f64::INFINITY
    } else {
        under_half / (1.0 - prev_below) / (1.0 - prev)
    };
    (pool_above, pool_above + pool_below)
}

fn drain_life_pool(i: usize, mut rem: f64, spec: &PoolSpec, state: &mut PoolState) {
    if spec.prevented_total > 0.0 {
        let half = spec.life * 0.5;
        let prev = (spec.prevented_life_loss / 100.0).min(1.0);
        let prev_below = (spec.prevented_below_half / 100.0).min(1.0);
        let (pool_above, can_take) = prevented_life_can_take(state.life, half, prev, prev_below);
        if can_take < rem {
            state.overkill += rem - can_take;
            rem = can_take;
        }
        if spec.prevented_below_half == 0.0 {
            let loss = rem * prev;
            state.life_loss_over_time += loss;
            rem -= loss;
            state.lost[i].life_loss_prevented = shown(loss);
        } else {
            let split = rem.min(pool_above);
            let lost = split * (1.0 - prev);
            let mut prevented = split * prev;
            state.life_loss_over_time += split * prev;
            state.life -= lost;
            rem -= split;
            state.lost[i].life = Some(lost);
            if state.life <= half {
                let unspec = rem * prev;
                state.life_loss_over_time += unspec;
                rem -= unspec;
                let spec_below = rem * prev_below;
                state.life_below_half_loss_over_time += spec_below;
                rem -= spec_below;
                prevented += unspec + spec_below;
            }
            state.lost[i].life_loss_prevented = shown(prevented);
        }
    }
    if state.life > 0.0 {
        let taken = rem.min(state.life);
        state.life -= taken;
        rem -= taken;
        let before = state.lost[i].life.unwrap_or(0.0);
        state.lost[i].life = Some(before + taken.max(0.0));
    }
    state.overkill += rem;
    state.lost[i].overkill = shown(rem);
}

fn deduct_shared_rem(arr: &mut [f64; 5], damages: &[Option<f64>; 5], taken: f64, do_floor: bool) {
    for (slot, d) in arr.iter_mut().zip(damages) {
        if d.is_some() {
            let next = (*slot - taken).max(0.0);
            *slot = if do_floor { next.floor() } else { next };
        }
    }
}

fn drain_type_damage(
    i: usize,
    kind: &str,
    raw_rem: f64,
    spec: &PoolSpec,
    state: &mut PoolState,
    ctx: &mut DrainContext,
) {
    let mut rem = drain_buffers(i, kind, raw_rem, spec, state);
    let mom_eff = (spec.shared_mom + spec.typed_mom[i]).min(100.0) / 100.0;
    let bypass = spec.es_bypass[i] / 100.0;
    let es_pool = ctx.es_rem[i];
    if state.es > 0.0 && !spec.eb_protects_mana && bypass < 1.0 {
        let taken = (rem * (1.0 - bypass)).min(es_pool);
        deduct_shared_rem(&mut ctx.es_rem, &ctx.damages, taken, false);
        state.es -= taken;
        rem -= taken;
        state.lost[i].energy_shield = shown(taken);
    }
    if mom_eff > 0.0 {
        let mut mom_dmg = (rem * mom_eff).ceil();
        if spec.eb_protects_mana && state.es > 0.0 && bypass < 1.0 {
            let taken = (mom_dmg * (1.0 - bypass)).min(es_pool).ceil();
            deduct_shared_rem(&mut ctx.es_rem, &ctx.damages, taken, true);
            state.es -= taken;
            rem -= taken;
            mom_dmg -= taken;
            state.lost[i].energy_shield = shown(taken);
        }
        let taken = mom_dmg.min(ctx.mom_rem[i]).ceil();
        deduct_shared_rem(&mut ctx.mom_rem, &ctx.damages, taken, true);
        state.mana -= taken;
        rem -= taken;
        state.lost[i].mana = shown(taken);
    }
    drain_life_pool(i, rem, spec, state);
}

fn finalize_pool_state(
    state: &mut PoolState,
    spec: &PoolSpec,
    ctx: &DrainContext,
    ward_before: f64,
) {
    let mut min_mom = f64::INFINITY;
    let mut min_es = f64::INFINITY;
    for (i, d) in ctx.damages.iter().enumerate() {
        if d.is_some() {
            min_mom = min_mom.min(ctx.mom_rem[i]);
            min_es = min_es.min(ctx.es_rem[i]);
        }
    }
    let life_rem = if state.life >= 1.0 {
        calc_life_hit_pool(
            state.life,
            spec.life,
            spec.prevented_life_loss,
            spec.prevented_below_half,
        )
    } else {
        0.0
    };
    state.hit_pool_remaining = (life_rem
        + if min_mom.is_finite() { min_mom } else { 0.0 }
        + if min_es.is_finite() { min_es } else { 0.0 })
    .floor();
    if state.ward < ward_before {
        state.ward_active_chance *= spec.ward_avoid_break;
        state.ward = if spec.ward_avoid_break > 0.0 {
            ward_before
        } else {
            0.0
        };
    }
    state.ward = state.ward.floor();
    state.es = state.es.floor();
    state.mana = state.mana.floor();
    state.life = state.life.floor();
    state.life_loss_over_time = state.life_loss_over_time.ceil();
    state.life_below_half_loss_over_time = state.life_below_half_loss_over_time.ceil();
    state.overkill = state.overkill.ceil();
}

/// Redirects the damage of type `i` to the ally pools, and gives the rest.
fn drain_allies(i: usize, mut rem: f64, spec: &PoolSpec, state: &mut PoolState) -> f64 {
    let pools = state.ally_remaining.iter_mut().zip(&spec.ally_pools);
    for (index, (remaining, ally)) in pools.enumerate() {
        if *remaining > 0.0 {
            let redirected = (rem * ally.percent).min(*remaining);
            *remaining = (*remaining - redirected).floor();
            rem -= redirected;
            if let Some(lost) = state.lost[i].allies.get_mut(index) {
                *lost = shown(redirected);
            }
        }
    }
    rem
}

/// Reduces pools by one incoming hit (`calcs.reducePoolsByDamage`).
pub(in crate::calc::defence) fn reduce_pools_by_damage(
    state: Option<PoolState>,
    raw_damages: [f64; 5],
    spec: &PoolSpec,
) -> PoolState {
    let mut state = state.unwrap_or_else(|| PoolState::from_spec(spec));
    let mut damages = [None; 5];
    for (slot, d) in damages.iter_mut().zip(raw_damages) {
        if d > 0.0 {
            *slot = Some(d.ceil());
        }
    }
    let ward_before = state.ward.max(0.0);
    state.clamp_non_negative();
    state.lost = Default::default();
    let mut ctx = init_mom_es_remaining(spec, &state, damages);
    for (i, kind) in DAMAGE_TYPES.iter().enumerate() {
        if let Some(rem) = ctx.damages[i] {
            let rem = drain_allies(i, rem, spec, &mut state);
            state.recoupable[i] += rem;
            drain_type_damage(i, kind, rem, spec, &mut state, &mut ctx);
        }
    }
    finalize_pool_state(&mut state, spec, &ctx, ward_before);
    state
}
