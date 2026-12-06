//! Iterative pool-drain simulation (`numberOfHitsToDie` and `reducePoolsByDamage` in
//! `CalcDefence.lua`).

use super::pools::{DAMAGE_TYPES, PoolSpec, calc_life_hit_pool, is_elemental};

const MAX_EHP_DAMAGE: f64 = 100_000_000.0;
const MAX_EHP_ITERATIONS: u32 = 50;
const EHP_SPEED_UP: f64 = 8.0;
const EHP_LIMITED_SPEED_UP: f64 = 4.0;

/// Tracking options and outputs for EHP pool drain simulation.
pub(super) struct DrainResult {
    pub(super) num_hits: f64,
    pub(super) recoupable: [f64; 5],
    pub(super) life_loss_over_time: f64,
    pub(super) life_below_half_loss_over_time: f64,
}

#[derive(Clone)]
struct PoolState {
    aegis_shared: f64,
    aegis_ele: f64,
    aegis_typed: [f64; 5],
    guard_shared: f64,
    guard_typed: [f64; 5],
    ward: f64,
    ward_active_chance: f64,
    ally_remaining: Vec<f64>,
    es: f64,
    mana: f64,
    life: f64,
    overkill: f64,
    hit_pool_remaining: f64,
    recoupable: [f64; 5],
    life_loss_over_time: f64,
    life_below_half_loss_over_time: f64,
}

impl PoolState {
    fn from_spec(spec: &PoolSpec) -> Self {
        Self {
            aegis_shared: spec.shared_aegis,
            aegis_ele: spec.shared_ele_aegis,
            aegis_typed: spec.typed_aegis,
            guard_shared: spec.shared_guard,
            guard_typed: spec.typed_guard,
            ward: spec.ward,
            ward_active_chance: if spec.ward > 0.0 { 1.0 } else { 0.0 },
            ally_remaining: spec.ally_pools.iter().map(|a| a.life).collect(),
            es: spec.es_cap,
            mana: spec.mana_unreserved,
            life: spec.life_recoverable,
            overkill: 0.0,
            hit_pool_remaining: 0.0,
            recoupable: [0.0; 5],
            life_loss_over_time: 0.0,
            life_below_half_loss_over_time: 0.0,
        }
    }

    fn clamp_non_negative(&mut self) {
        self.ward = self.ward.max(0.0);
        self.es = self.es.max(0.0);
        self.mana = self.mana.max(0.0);
        self.life = self.life.max(0.0);
        self.overkill = 0.0;
    }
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
    if state.aegis_typed[i] > 0.0 {
        let taken = rem.min(state.aegis_typed[i]);
        state.aegis_typed[i] -= taken;
        rem -= taken;
    }
    if is_elemental(kind) && state.aegis_ele > 0.0 {
        let taken = rem.min(state.aegis_ele);
        state.aegis_ele -= taken;
        rem -= taken;
    }
    if state.aegis_shared > 0.0 {
        let taken = rem.min(state.aegis_shared);
        state.aegis_shared -= taken;
        rem -= taken;
    }
    if state.guard_typed[i] > 0.0 {
        let taken = (rem * spec.typed_guard_rate[i] / 100.0).min(state.guard_typed[i]);
        state.guard_typed[i] = (state.guard_typed[i] - taken).floor();
        rem -= taken;
    }
    if state.guard_shared > 0.0 {
        let taken = (rem * spec.shared_guard_rate / 100.0).min(state.guard_shared);
        state.guard_shared = (state.guard_shared - taken).floor();
        rem -= taken;
    }
    if state.ward > 0.0 {
        let mut taken = (rem * (1.0 - spec.ward_bypass / 100.0)).min(state.ward);
        state.ward -= taken;
        taken *= state.ward_active_chance;
        rem -= taken;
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

fn drain_life_pool(mut rem: f64, spec: &PoolSpec, state: &mut PoolState) {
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
        } else {
            let split = rem.min(pool_above);
            let lost = split * (1.0 - prev);
            state.life_loss_over_time += split * prev;
            state.life -= lost;
            rem -= split;
            if state.life <= half {
                let unspec = rem * prev;
                state.life_loss_over_time += unspec;
                rem -= unspec;
                let spec_below = rem * prev_below;
                state.life_below_half_loss_over_time += spec_below;
                rem -= spec_below;
            }
        }
    }
    if state.life > 0.0 {
        let taken = rem.min(state.life);
        state.life -= taken;
        rem -= taken;
    }
    state.overkill += rem;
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
    }
    if mom_eff > 0.0 {
        let mut mom_dmg = (rem * mom_eff).ceil();
        if spec.eb_protects_mana && state.es > 0.0 && bypass < 1.0 {
            let taken = (mom_dmg * (1.0 - bypass)).min(es_pool).ceil();
            deduct_shared_rem(&mut ctx.es_rem, &ctx.damages, taken, true);
            state.es -= taken;
            rem -= taken;
            mom_dmg -= taken;
        }
        let taken = mom_dmg.min(ctx.mom_rem[i]).ceil();
        deduct_shared_rem(&mut ctx.mom_rem, &ctx.damages, taken, true);
        state.mana -= taken;
        rem -= taken;
    }
    drain_life_pool(rem, spec, state);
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

/// Reduces pools by one incoming hit (`calcs.reducePoolsByDamage`).
fn reduce_pools_by_damage(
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
    let mut ctx = init_mom_es_remaining(spec, &state, damages);
    for (i, kind) in DAMAGE_TYPES.iter().enumerate() {
        if let Some(mut rem) = ctx.damages[i] {
            for (remaining, ally) in state.ally_remaining.iter_mut().zip(&spec.ally_pools) {
                if *remaining > 0.0 {
                    let redirected = (rem * ally.percent).min(*remaining);
                    *remaining = (*remaining - redirected).floor();
                    rem -= redirected;
                }
            }
            state.recoupable[i] += rem;
            drain_type_damage(i, kind, rem, spec, &mut state, &mut ctx);
        }
    }
    finalize_pool_state(&mut state, spec, &ctx, ward_before);
    state
}

fn scaled_step_damage(damage_in: [f64; 5], mult: f64) -> ([f64; 5], f64) {
    let mut dmg = [0.0; 5];
    let mut damage_total = 0.0;
    for (slot, d) in dmg.iter_mut().zip(damage_in) {
        *slot = if d > 0.0 { d * mult } else { 0.0 };
        damage_total += d;
    }
    (dmg, damage_total)
}

struct SpeedupCtx<'a> {
    damage_in: [f64; 5],
    spec: &'a PoolSpec,
    spec_run: &'a PoolSpec,
    cycles: f64,
    limit_speedup: bool,
}

fn speedup_mult(
    ctx: &SpeedupCtx<'_>,
    pool: &PoolState,
    cycles_ran: &mut bool,
    iterations: &mut u32,
) -> Option<f64> {
    let ward_active = ctx.spec_run.ward_avoid_break < 1.0 && pool.ward_active_chance > 0.01;
    if *cycles_ran || ward_active || pool.life <= 0.0 || *iterations >= MAX_EHP_ITERATIONS {
        return Some(1.0);
    }
    let factor = if ctx.limit_speedup {
        EHP_LIMITED_SPEED_UP
    } else {
        EHP_SPEED_UP
    };
    let scaled = ctx.damage_in.map(|d| d * factor);
    let sub = hits_to_die_inner(
        scaled,
        ctx.spec,
        ctx.cycles * factor,
        ctx.limit_speedup,
        iterations,
    );
    if sub.num_hits.is_infinite() {
        return None;
    }
    *cycles_ran = true;
    Some(((sub.num_hits - 1.0) * factor - 1.0).max(1.0))
}

fn finish_hits_to_die(
    damage_in: [f64; 5],
    pool: &PoolState,
    cycles: f64,
    damage_total: f64,
    mut num_hits: f64,
) -> f64 {
    if pool.life == 0.0 && (cycles - 1.0).abs() < f64::EPSILON && damage_total > 0.0 {
        num_hits -= pool.overkill / damage_total;
    }
    let total_dmg: f64 = damage_in.iter().map(|d| d * num_hits).sum();
    if pool.life >= 0.0 && total_dmg >= MAX_EHP_DAMAGE {
        return f64::INFINITY;
    }
    if num_hits.is_nan() {
        0.0
    } else {
        num_hits.max(0.0)
    }
}

fn hits_to_die_inner(
    damage_in: [f64; 5],
    spec: &PoolSpec,
    cycles: f64,
    limit_speedup: bool,
    iterations: &mut u32,
) -> DrainResult {
    let inf = || DrainResult {
        num_hits: f64::INFINITY,
        recoupable: [0.0; 5],
        life_loss_over_time: 0.0,
        life_below_half_loss_over_time: 0.0,
    };
    let sum_in: f64 = damage_in.iter().sum();
    let ward_immortal =
        (spec.ward_avoid_break - 1.0).abs() < f64::EPSILON && spec.ward > 0.0 && sum_in < spec.ward;
    if sum_in == 0.0 || ward_immortal {
        return inf();
    }
    let mut spec_run = spec.clone();
    if spec.ward_avoid_break < 1.0 && cycles > 1.0 {
        spec_run.ward = 0.0;
    }
    let mut pool = PoolState::from_spec(&spec_run);
    let mut num_hits = 0.0;
    let mut mult = 1.0;
    let mut cycles_ran = false;
    let mut damage_total = 0.0;
    while pool.life > 0.0 && *iterations < MAX_EHP_ITERATIONS {
        *iterations += 1;
        let (dmg, total) = scaled_step_damage(damage_in, mult);
        damage_total = total;
        pool = reduce_pools_by_damage(Some(pool), dmg, &spec_run);
        if pool.life > 0.0 && damage_total >= MAX_EHP_DAMAGE {
            return inf();
        }
        let speedup = SpeedupCtx {
            damage_in,
            spec,
            spec_run: &spec_run,
            cycles,
            limit_speedup,
        };
        let Some(next_mult) = speedup_mult(&speedup, &pool, &mut cycles_ran, iterations) else {
            return inf();
        };
        mult = next_mult;
        num_hits += mult;
    }
    DrainResult {
        num_hits: finish_hits_to_die(damage_in, &pool, cycles, damage_total, num_hits),
        recoupable: pool.recoupable,
        life_loss_over_time: pool.life_loss_over_time,
        life_below_half_loss_over_time: pool.life_below_half_loss_over_time,
    }
}

/// Iterative pool simulation (`numberOfHitsToDie` in `CalcDefence.lua`).
pub(super) fn number_of_hits_to_die(
    damage_in: [f64; 5],
    spec: &PoolSpec,
    limit_speedup: bool,
) -> DrainResult {
    let mut iterations = 0;
    hits_to_die_inner(damage_in, spec, 1.0, limit_speedup, &mut iterations)
}

/// Returns `(overkill - hit_pool_remaining)` for max-hit conversion smoothing.
pub(super) fn pool_overkill(damages: [f64; 5], spec: &PoolSpec) -> f64 {
    let state = reduce_pools_by_damage(None, damages, spec);
    state.overkill - state.hit_pool_remaining
}

#[cfg(test)]
mod tests {
    use super::super::pools::build_pools;
    use super::*;
    use crate::calc::output::Poe1CalcOutput;
    use crate::calc::setup::test_env::{empty_env, empty_inputs};

    #[test]
    fn frost_shield_is_shared_across_damage_types_and_hits()
    -> Result<(), Box<dyn std::error::Error>> {
        let (doc, tree, data) = empty_inputs()?;
        let env = empty_env(&doc, &tree, &data)?;
        let mut output = Poe1CalcOutput::default();
        output.set("Life", 100.0);
        output.set("FrostShieldLife", 50.0);
        output.set("FrostShieldDamageMitigation", 50.0);
        let (spec, pools) = build_pools(&env, &mut output);
        assert_eq!(pools, [150.0; 5]);
        let hits = number_of_hits_to_die([20.0, 0.0, 0.0, 0.0, 30.0], &spec, true);
        assert_eq!(hits.num_hits, 3.0);
        assert_eq!(hits.recoupable, [40.0, 0.0, 0.0, 0.0, 60.0]);
        Ok(())
    }
}
