//! Iterative pool-drain simulation (`numberOfHitsToDie` and `reducePoolsByDamage` in
//! `CalcDefence.lua`).

mod drain;
mod gain;
mod state;

pub(super) use self::drain::reduce_pools_by_damage;
pub(super) use self::gain::{EhpFactors, GainWhenHit, ehp_mitigation_factors};
pub(super) use self::state::DrainResult;
pub(super) use self::state::PoolState;
use pob_data_gen::constants::Poe1MiscConstants;

use super::pools::PoolSpec;

/// Speed-up factor of the search when the pools gain or lose more than the hits take.
const EHP_LIMITED_SPEED_UP: f64 = 4.0;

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
    gain: GainWhenHit,
    misc: &'a Poe1MiscConstants,
}

fn speedup_mult(
    ctx: &SpeedupCtx<'_>,
    pool: &PoolState,
    cycles_ran: &mut bool,
    iterations: &mut u32,
) -> Option<f64> {
    let ward_active = ctx.spec_run.ward_avoid_break < 1.0 && pool.ward_active_chance > 0.01;
    let max_iterations = ctx.misc.ehp_calc_max_iterations_to_calc;
    if *cycles_ran || ward_active || pool.life <= 0.0 || *iterations >= max_iterations {
        return Some(1.0);
    }
    let factor = if ctx.limit_speedup {
        EHP_LIMITED_SPEED_UP
    } else {
        ctx.misc.ehp_calc_speed_up
    };
    let scaled = ctx.damage_in.map(|d| d * factor);
    let sub = hits_to_die_inner(
        scaled,
        ctx.spec,
        ctx.cycles * factor,
        ctx.limit_speedup,
        ctx.gain.for_speedup(),
        (ctx.misc, iterations),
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
    (damage_total, max_damage): (f64, f64),
    mut num_hits: f64,
) -> f64 {
    if pool.life == 0.0 && (cycles - 1.0).abs() < f64::EPSILON && damage_total > 0.0 {
        num_hits -= pool.overkill / damage_total;
    }
    let total_dmg: f64 = damage_in.iter().map(|d| d * num_hits).sum();
    if pool.life >= 0.0 && total_dmg >= max_damage {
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
    gain: GainWhenHit,
    (misc, iterations): (&Poe1MiscConstants, &mut u32),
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
    let mut arctic_hits = if cycles > 1.0 { 0.0 } else { spec.arctic_hits };
    let mut num_hits = 0.0;
    let mut mult = 1.0;
    let mut cycles_ran = false;
    let mut damage_total = 0.0;
    while pool.life > 0.0 && *iterations < misc.ehp_calc_max_iterations_to_calc {
        *iterations += 1;
        let arctic_share = (arctic_hits / mult).clamp(0.0, 1.0);
        arctic_hits -= mult;
        let taken = 1.0 - spec.arctic_mitigation * arctic_share;
        let (dmg, total) = scaled_step_damage(damage_in, mult * taken);
        damage_total = total;
        gain.apply_pre_hit(&mut pool, &spec_run, mult, cycles);
        pool = reduce_pools_by_damage(Some(pool), dmg, &spec_run);
        if pool.life > 0.0 && damage_total >= misc.ehp_calc_max_damage {
            return inf();
        }
        gain.apply_post_hit(&mut pool, &spec_run);
        let speedup = SpeedupCtx {
            damage_in,
            spec,
            spec_run: &spec_run,
            cycles,
            limit_speedup,
            gain,
            misc,
        };
        let Some(next_mult) = speedup_mult(&speedup, &pool, &mut cycles_ran, iterations) else {
            return inf();
        };
        mult = next_mult;
        num_hits += mult;
    }
    DrainResult {
        num_hits: finish_hits_to_die(
            damage_in,
            &pool,
            cycles,
            (damage_total, misc.ehp_calc_max_damage),
            num_hits,
        ),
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
    gain: GainWhenHit,
    misc: &Poe1MiscConstants,
) -> DrainResult {
    let mut iterations = 0;
    let search = (misc, &mut iterations);
    hits_to_die_inner(damage_in, spec, 1.0, limit_speedup, gain, search)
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
    use crate::calc::setup::test_env::empty_inputs;

    #[test]
    fn frost_shield_is_shared_across_damage_types_and_hits()
    -> Result<(), Box<dyn std::error::Error>> {
        let inputs = empty_inputs()?;
        let env = inputs.env()?;
        let mut output = Poe1CalcOutput::default();
        output.set("Life", 100.0);
        output.set("FrostShieldLife", 50.0);
        output.set("FrostShieldDamageMitigation", 50.0);
        let (spec, pools) = build_pools(&env, &mut output);
        assert_eq!(pools, [150.0; 5]);
        let hits = number_of_hits_to_die(
            [20.0, 0.0, 0.0, 0.0, 30.0],
            &spec,
            true,
            GainWhenHit::default(),
            &env.constants.misc,
        );
        assert_eq!(hits.num_hits, 3.0);
        assert_eq!(hits.recoupable, [40.0, 0.0, 0.0, 0.0, 60.0]);
        Ok(())
    }
}
