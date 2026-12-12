//! Hit pools, maximum hit taken, and multi-hit pool depletion (`CalcDefence.lua`).

use pob_core::BreakdownUnit::{Multiplier, Number, Percent};
use pob_core::breakdown::StatBreakdown;

use pob_core::mod_db::{ModStore, ModType};

use super::super::output::CalcOutput;
use super::super::setup::Env;
use super::buffers::Buffers;
use super::life_loss::{HitTotals, LifeLossRule};
use super::reduce::{HitState, reduce_pools_one_hit};
use super::{ARMOUR_RATIO, Mitigation, TYPE_COUNT, TYPE_NAMES, cfg, number};

/// Effective life, mana, and energy shield pools for hit survivability.
#[derive(Debug, Clone, Copy)]
pub(super) struct PoolInfo {
    pub life: f64,
    pub mana: f64,
    pub shield: f64,
    pub ward: f64,
    pub chaos_double: f64,
    /// `EternalLife`: the bypassed part of damage that Energy Shield absorbs is prevented.
    pub eternal_life: bool,
    /// Life loss that is taken over time instead. `None` when the character prevents none.
    pub life_loss: Option<LifeLossRule>,
    /// What takes damage before the player.
    pub buffers: Buffers,
}

pub(super) fn pools_info(env: &Env, out: &CalcOutput) -> PoolInfo {
    let c = cfg();
    let life = out
        .number("LifeRecoverable")
        .unwrap_or_else(|| number(out, "LifeUnreserved").max(1.0));
    let mana = if env.db.flag(&["BloodMagic"], &c) {
        0.0
    } else {
        let unres = number(out, "ManaUnreserved");
        if unres > 0.0 || out.number("ManaUnreserved").is_some() {
            unres.max(0.0)
        } else {
            number(out, "Mana")
        }
    };
    let shield = out
        .number("EnergyShieldRecoveryCap")
        .unwrap_or_else(|| number(out, "EnergyShield"))
        .max(0.0);
    let chaos_double = if env.db.flag(&["ChaosNotDoubleESDamage"], &c) {
        1.0
    } else {
        2.0
    };
    let ward = if env.db.sum(ModType::Base, &["WardBypass"], &c) == 0.0 {
        number(out, "Ward")
    } else {
        0.0
    };
    PoolInfo {
        life,
        mana,
        shield,
        ward,
        chaos_double,
        eternal_life: env.db.flag(&["EternalLife"], &c),
        life_loss: LifeLossRule::from_output(env, out),
        buffers: Buffers::new(out),
    }
}

/// Max hit contribution of one destination type and whether upstream smoothing is requested
/// (`CalcDefence.lua:3711-3754`). The cap uses the source type's `max_reduction`.
fn solve_part_max_hit(
    mit: Mitigation,
    pool: f64,
    convert_mult: f64,
    src_max_reduction: f64,
) -> (f64, bool) {
    let dr_kept = 1.0 - mit.total_dr / 100.0;
    if convert_mult <= 0.0 && mit.flat.max(0.0) * mit.taken >= pool {
        return (0.0, false);
    }
    if mit.taken <= 0.0 || mit.resist_mult <= 0.0 || convert_mult <= 0.0 {
        return (f64::INFINITY, false);
    }
    if mit.applied_armour <= 0.0 && (convert_mult - 1.0).abs() < 1e-9 {
        if dr_kept <= 0.0 {
            return (f64::INFINITY, false);
        }
        return (
            (pool / convert_mult / (mit.resist_mult * dr_kept) - mit.flat).max(0.0) / mit.taken,
            false,
        );
    }
    let one_minus_flat_plus_ovw = 1.0 - mit.flat_reduction / 100.0 + mit.overwhelm / 100.0;
    let hp_term = (pool / mit.taken - mit.flat) / (convert_mult * mit.resist_mult);
    let quad_a = ARMOUR_RATIO * convert_mult * one_minus_flat_plus_ovw;
    let quad_b = mit.applied_armour * (one_minus_flat_plus_ovw - 1.0)
        - hp_term * ARMOUR_RATIO * convert_mult;
    let quad_c = -hp_term * mit.applied_armour;
    let raw = if quad_a == 0.0 {
        f64::INFINITY
    } else {
        let disc = (quad_b * quad_b - 4.0 * quad_a * quad_c).max(0.0).sqrt();
        (disc - quad_b) / (2.0 * quad_a)
    };
    let no_dr_max_hit =
        pool / convert_mult / mit.resist_mult / mit.taken * (1.0 - mit.flat * mit.taken / pool);
    let max_dr_kept = 1.0 - (src_max_reduction - mit.overwhelm) / 100.0;
    let max_dr_max_hit = if max_dr_kept > 0.0 {
        no_dr_max_hit / max_dr_kept
    } else {
        f64::INFINITY
    };
    let hit = raw.min(max_dr_max_hit).max(no_dr_max_hit).floor();
    (hit, (convert_mult - 1.0).abs() >= 1e-9)
}

pub(super) fn mom_and_bypass(out: &CalcOutput) -> ([f64; TYPE_COUNT], [f64; TYPE_COUNT]) {
    let mom_base = number(out, "sharedMindOverMatter");
    let mut mom = [0.0; TYPE_COUNT];
    let mut bypass = [0.0; TYPE_COUNT];
    for (idx, name) in TYPE_NAMES.iter().enumerate() {
        mom[idx] =
            ((mom_base + number(out, &format!("{name}MindOverMatter"))) / 100.0).clamp(0.0, 1.0);
        bypass[idx] = (number(out, &format!("{name}EnergyShieldBypass")) / 100.0).clamp(0.0, 1.0);
    }
    (mom, bypass)
}

struct SmoothCtx<'a> {
    out: &'a CalcOutput,
    pools: &'a PoolInfo,
    mits: &'a [Mitigation; TYPE_COUNT],
    shares: &'a [f64; TYPE_COUNT],
    mom: &'a [f64; TYPE_COUNT],
    bypass: &'a [f64; TYPE_COUNT],
}

fn smoothing_step(
    ctx: &SmoothCtx<'_>,
    incoming: f64,
    pass: usize,
    prev_overkill: Option<f64>,
) -> (f64, f64) {
    let mut taken = [0.0; TYPE_COUNT];
    for (dst, &share) in ctx.shares.iter().enumerate() {
        if share > 0.0 || ctx.mits[dst].flat != 0.0 {
            taken[dst] = ctx.mits[dst].damage_taken(incoming * share);
        }
    }
    let mut state = HitState::new(ctx.pools);
    let outcome = reduce_pools_one_hit(&mut state, ctx.pools, &taken, ctx.mom, ctx.bypass);
    let pass_overkill = outcome.overkill - outcome.hit_pool_remaining;
    let pass_ratio = ctx
        .shares
        .iter()
        .enumerate()
        .filter(|(_, s)| **s > 0.0)
        .filter_map(|(dst, _)| ctx.out.number(&format!("{}TotalHitPool", TYPE_NAMES[dst])))
        .filter(|&part_pool| part_pool > 0.0)
        .map(|part_pool| (pass_overkill + part_pool) / part_pool)
        .fold(0.0_f64, f64::max);
    let ratio = if pass_ratio <= 0.0 { 1.0 } else { pass_ratio };
    let step_size = prev_overkill
        .filter(|&prev| prev != 0.0)
        .map_or(1.0, |prev| ((pass_overkill - prev) / prev).abs().min(2.0));
    let step_adjust = if step_size > 1.0 {
        -pass_overkill / step_size
    } else if pass > 0 {
        -pass_overkill * step_size
    } else {
        0.0
    };
    ((incoming + step_adjust) / ratio.sqrt(), pass_overkill)
}

fn smooth_converted_max_hit(
    env: &Env,
    out: &CalcOutput,
    pools: &PoolInfo,
    mits: &[Mitigation; TYPE_COUNT],
    shares: &[f64; TYPE_COUNT],
    initial: f64,
) -> f64 {
    let (mom, bypass) = mom_and_bypass(out);
    let ctx = SmoothCtx {
        out,
        pools,
        mits,
        shares,
        mom: &mom,
        bypass: &bypass,
    };
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "Clamped to small positive pass count."
    )]
    let passes = env.misc.max_hit_smoothing_passes.clamp(1.0, 16.0) as usize;
    let mut incoming = initial;
    let mut prev_overkill: Option<f64> = None;
    for pass in 0..passes {
        let (next, overkill) = smoothing_step(&ctx, incoming, pass, prev_overkill);
        incoming = next;
        prev_overkill = Some(overkill);
        if overkill > -1.0 && overkill < 1.0 {
            break;
        }
    }
    incoming
}

/// Computes maximum hit taken for incoming damage type `src`, supporting `DamageTakenAs`.
pub(super) fn max_hit_for_type(
    env: &Env,
    out: &CalcOutput,
    pools: &PoolInfo,
    mits: &[Mitigation; TYPE_COUNT],
    shares: &[f64; TYPE_COUNT],
    (src, enemy_damage_mult): (usize, f64),
    mut detail: Option<&mut StatBreakdown>,
) -> Option<(f64, bool)> {
    if enemy_damage_mult <= 0.0 {
        return None;
    }
    let mut part_min = f64::INFINITY;
    let mut use_smoothing = false;
    for (dst, &share) in shares.iter().enumerate() {
        if share > 0.0 || mits[dst].flat != 0.0 {
            // An omitted TotalHitPool indicates an infinite hit pool (e.g. 100% LifeLossPrevented).
            let Some(total_hit_pool) = out.number(&format!("{}TotalHitPool", TYPE_NAMES[dst]))
            else {
                use_smoothing |= (share - 1.0).abs() >= 1e-9;
                continue;
            };
            let (hit, smooth) =
                solve_part_max_hit(mits[dst], total_hit_pool, share, mits[src].max_reduction);
            if let Some(b) = detail.as_deref_mut() {
                let name = TYPE_NAMES[dst];
                let m = mits[dst];
                b.add_components(&[
                    (&format!("{name} hit pool"), total_hit_pool, Number),
                    (&format!("Damage taken as {name}"), share * 100.0, Percent),
                    (
                        &format!("{name} resistance multiplier"),
                        m.resist_mult,
                        Multiplier,
                    ),
                    (&format!("{name} armour applied"), m.applied_armour, Number),
                    (
                        &format!("{name} additional damage reduction"),
                        m.flat_reduction,
                        Percent,
                    ),
                    (
                        &format!("{name} damage taken multiplier after reduction"),
                        m.taken,
                        Multiplier,
                    ),
                    (&format!("{name} overwhelm"), m.overwhelm, Percent),
                    (&format!("{name} maximum hit before smoothing"), hit, Number),
                ]);
            }
            part_min = part_min.min(hit);
            use_smoothing |= smooth;
        }
    }
    if !part_min.is_finite() {
        return None;
    }
    let raw = if use_smoothing {
        smooth_converted_max_hit(env, out, pools, mits, shares, part_min)
    } else {
        part_min
    };
    if let Some(b) = detail {
        b.add_components(&[
            ("Damage reduction cap", mits[src].max_reduction, Percent),
            ("Hit limit before enemy damage multiplier", raw, Number),
            ("Enemy damage multiplier", enemy_damage_mult, Multiplier),
        ]);
    }
    let final_hit = (raw / enemy_damage_mult).round();
    final_hit.is_finite().then_some((final_hit, use_smoothing))
}

struct HitParams<'a> {
    pools: &'a PoolInfo,
    mom: [f64; TYPE_COUNT],
    bypass: [f64; TYPE_COUNT],
    max_damage: f64,
    max_iterations: usize,
    speed_up: f64,
    gain_on_hit: Option<[f64; 4]>,
}

fn next_accel_mult(
    params: &HitParams<'_>,
    taken: &[f64; TYPE_COUNT],
    cycles: f64,
    iterations: &mut usize,
) -> Option<f64> {
    let scaled = taken.map(|d| d * params.speed_up);
    let rec = hits_to_die_rec(params, &scaled, cycles * params.speed_up, iterations, None);
    rec.is_finite()
        .then(|| ((rec - 1.0) * params.speed_up - 1.0).max(1.0))
}

fn finalize_hits(
    life: f64,
    total_in: f64,
    mut num_hits: f64,
    last_overkill: f64,
    cycles: f64,
    max_damage: f64,
) -> f64 {
    if life <= 0.0 && (cycles - 1.0).abs() < f64::EPSILON {
        num_hits -= last_overkill / total_in;
    }
    if life >= 0.0 && total_in * num_hits >= max_damage {
        return f64::INFINITY;
    }
    if num_hits.is_nan() {
        0.0
    } else {
        num_hits.max(0.0)
    }
}

fn simulate_hit(
    state: &mut HitState,
    params: &HitParams<'_>,
    taken: &[f64; TYPE_COUNT],
    hit_count: f64,
) -> (f64, [f64; TYPE_COUNT]) {
    if let Some(gain) = params.gain_on_hit.filter(|_| hit_count > 1.0) {
        state.gain(params.pools, gain, hit_count - 1.0, hit_count);
    }
    let outcome = reduce_pools_one_hit(state, params.pools, taken, &params.mom, &params.bypass);
    if let Some(gain) = params.gain_on_hit.filter(|_| state.life > 0.0) {
        state.gain(params.pools, gain, 1.0, 1.0);
    }
    (outcome.overkill, outcome.recoupable)
}

fn hits_to_die_rec(
    params: &HitParams<'_>,
    taken: &[f64; TYPE_COUNT],
    cycles: f64,
    iterations: &mut usize,
    mut totals: Option<&mut HitTotals>,
) -> f64 {
    let total_in: f64 = taken.iter().sum();
    if total_in <= 0.0 {
        return f64::INFINITY;
    }
    let mut state = HitState::new(params.pools);
    if cycles > 1.0 {
        state.ward = 0.0;
    }
    let mut num_hits = 0.0;
    let mut iter_mult = 1.0;
    let mut cycles_ran = false;
    let mut last_overkill = 0.0;
    while state.life > 0.0 && *iterations < params.max_iterations {
        *iterations += 1;
        let hit_dmg = taken.map(|d| d * iter_mult);
        let (overkill, recoupable) = simulate_hit(&mut state, params, &hit_dmg, iter_mult * cycles);
        if let Some(totals) = totals.as_deref_mut() {
            totals.add_hit(&recoupable);
        }
        last_overkill = overkill;
        if state.life > 0.0 && total_in >= params.max_damage {
            return f64::INFINITY;
        }
        iter_mult = 1.0;
        if !cycles_ran && state.life > 0.0 && *iterations < params.max_iterations {
            let Some(next_mult) = next_accel_mult(params, taken, cycles, iterations) else {
                return f64::INFINITY;
            };
            iter_mult = next_mult;
            cycles_ran = true;
        }
        num_hits += iter_mult;
    }
    if let Some(totals) = totals {
        totals.add_life_loss(state.life_loss);
    }
    finalize_hits(
        state.life,
        total_in,
        num_hits,
        last_overkill,
        cycles,
        params.max_damage,
    )
}

/// Counts hits to die with recursive `speedUp = 8` pool depletion and final overkill subtraction
/// (`numberOfHitsToDie` upstream).
pub(super) fn number_of_hits_to_die(
    env: &Env,
    out: &CalcOutput,
    pools: &PoolInfo,
    taken: &[f64; TYPE_COUNT],
) -> f64 {
    hits_to_die(env, out, pools, taken, [0.0; 4], None)
}

/// Counts mitigated hits with resource gain. When tracking is enabled, adds each hit to
/// `totals.recoupable` (`TrackRecoupable` upstream) and the life loss over time to
/// `totals.life_loss` (`TrackLifeLossOverTime`). Tracking limits the speed-up to 4.
pub(super) fn mitigated_hits_to_die(
    env: &Env,
    out: &CalcOutput,
    pools: &PoolInfo,
    taken: &[f64; TYPE_COUNT],
    gain_on_hit: [f64; 4],
    totals: Option<&mut HitTotals>,
) -> f64 {
    hits_to_die(env, out, pools, taken, gain_on_hit, totals)
}

fn hits_to_die(
    env: &Env,
    out: &CalcOutput,
    pools: &PoolInfo,
    taken: &[f64; TYPE_COUNT],
    gain_on_hit: [f64; 4],
    totals: Option<&mut HitTotals>,
) -> f64 {
    let total_dmg: f64 = taken.iter().sum();
    if total_dmg <= 0.0 {
        return f64::INFINITY;
    }
    if pools.life <= 0.0 {
        return 0.0;
    }
    let (mom, bypass) = mom_and_bypass(out);
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "Clamped to positive iteration count."
    )]
    let max_iterations = env.misc.ehp_calc_max_iterations_to_calc.clamp(1.0, 1000.0) as usize;
    let gain_on_hit = gain_on_hit
        .iter()
        .any(|gain| gain.abs() > 0.0)
        .then_some(gain_on_hit);
    let params = HitParams {
        pools,
        mom,
        bypass,
        max_damage: env.misc.ehp_calc_max_damage,
        max_iterations,
        speed_up: if totals.is_some() || pools.life_loss.is_some() || gain_on_hit.is_some() {
            4.0
        } else {
            env.misc.ehp_calc_speed_up.max(1.0)
        },
        gain_on_hit,
    };
    let mut iterations = 0;
    hits_to_die_rec(&params, taken, 1.0, &mut iterations, totals)
}

#[cfg(test)]
mod tests {
    use super::{Buffers, CalcOutput, HitParams, LifeLossRule, PoolInfo, hits_to_die_rec};

    #[test]
    fn a_rounding_remainder_of_life_takes_one_more_hit() {
        // Life loss prevention leaves a rounding remainder of life after the hit that should kill.
        // Upstream takes one more hit, so it counts 12 hits, not 7.56 (`CalcDefence.lua:2105`).
        let pools = PoolInfo {
            life: 3874.0,
            mana: 502.0,
            shield: 279.0,
            ward: 0.0,
            chaos_double: 2.0,
            eternal_life: false,
            life_loss: Some(LifeLossRule {
                max_life: 3874.0,
                prevented: 20.0,
                prevented_below_half: 0.0,
                below_half_param: 0.0,
            }),
            buffers: Buffers::new(&CalcOutput::default()),
        };
        let params = HitParams {
            pools: &pools,
            mom: [0.0; 5],
            bypass: [0.0; 5],
            max_damage: 1e8,
            max_iterations: 50,
            speed_up: 4.0,
            gain_on_hit: None,
        };
        let taken = [371.650_45, 65.723_448, 65.723_448, 63.376_182, 97.802_75];
        let hits = hits_to_die_rec(&params, &taken, 1.0, &mut 0, None);
        assert_eq!(hits, 12.0);
    }
}
