//! Hit pools, maximum hit taken, and multi-hit pool depletion (`CalcDefence.lua`).

use pob_core::mod_db::ModStore;

use super::super::output::CalcOutput;
use super::super::setup::Env;
use super::{ARMOUR_RATIO, Mitigation, TYPE_COUNT, TYPE_NAMES, cfg, number};

/// Effective life, mana, and energy shield pools for hit survivability.
#[derive(Debug, Clone, Copy)]
pub(super) struct PoolInfo {
    pub life: f64,
    pub mana: f64,
    pub shield: f64,
    pub chaos_double: f64,
    /// `EternalLife`: the bypassed part of damage that Energy Shield absorbs is prevented.
    pub eternal_life: bool,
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
    PoolInfo {
        life,
        mana,
        shield,
        chaos_double,
        eternal_life: env.db.flag(&["EternalLife"], &c),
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
    if mit.taken <= 0.0 || mit.resist_mult <= 0.0 || convert_mult <= 0.0 {
        return (f64::INFINITY, false);
    }
    if mit.applied_armour <= 0.0 && (convert_mult - 1.0).abs() < 1e-9 {
        if dr_kept <= 0.0 {
            return (f64::INFINITY, false);
        }
        return (
            (pool / convert_mult / (mit.resist_mult * dr_kept) / mit.taken).max(0.0),
            false,
        );
    }
    let one_minus_flat_plus_ovw = 1.0 - mit.flat_reduction / 100.0 + mit.overwhelm / 100.0;
    let hp_term = pool / mit.taken / (convert_mult * mit.resist_mult);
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
    let no_dr_max_hit = pool / convert_mult / mit.resist_mult / mit.taken;
    let max_dr_kept = 1.0 - (src_max_reduction - mit.overwhelm) / 100.0;
    let max_dr_max_hit = if max_dr_kept > 0.0 {
        no_dr_max_hit / max_dr_kept
    } else {
        f64::INFINITY
    };
    let hit = raw.min(max_dr_max_hit).max(no_dr_max_hit).floor();
    (hit, (convert_mult - 1.0).abs() >= 1e-9)
}

fn mom_and_bypass(out: &CalcOutput) -> ([f64; TYPE_COUNT], [f64; TYPE_COUNT]) {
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
    pools: PoolInfo,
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
        if share > 0.0 {
            let conv = incoming * share;
            taken[dst] = (conv * ctx.mits[dst].mult_for_raw(conv)).round();
        }
    }
    let mut state = HitState {
        es: ctx.pools.shield,
        mana: ctx.pools.mana,
        life: ctx.pools.life,
    };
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
    pools: PoolInfo,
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
    let passes = env.misc("maxHitSmoothingPasses", 8.0).clamp(1.0, 16.0) as usize;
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
    pools: PoolInfo,
    mits: &[Mitigation; TYPE_COUNT],
    shares: &[f64; TYPE_COUNT],
    src: usize,
    enemy_damage_mult: f64,
) -> Option<f64> {
    if enemy_damage_mult <= 0.0 {
        return None;
    }
    let mut part_min = f64::INFINITY;
    let mut use_smoothing = false;
    for (dst, &share) in shares.iter().enumerate() {
        if share > 0.0 {
            // An omitted TotalHitPool indicates an infinite hit pool (e.g. 100% LifeLossPrevented).
            let Some(total_hit_pool) = out.number(&format!("{}TotalHitPool", TYPE_NAMES[dst]))
            else {
                use_smoothing |= (share - 1.0).abs() >= 1e-9;
                continue;
            };
            let (hit, smooth) =
                solve_part_max_hit(mits[dst], total_hit_pool, share, mits[src].max_reduction);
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
    let final_hit = (raw / enemy_damage_mult).round();
    final_hit.is_finite().then_some(final_hit)
}

struct HitState {
    es: f64,
    mana: f64,
    life: f64,
}

struct HitOutcome {
    overkill: f64,
    hit_pool_remaining: f64,
}

/// Energy Shield multiplier and bypass share applying to one damage type.
#[derive(Clone, Copy)]
struct EsRule {
    mult: f64,
    bypass: f64,
    eternal_life: bool,
}

fn absorb_one_type(
    state: &mut HitState,
    mut rem: f64,
    es_rule: EsRule,
    mom_eff: f64,
    es_rem: &mut Option<f64>,
    mom_rem: &mut Option<f64>,
) -> f64 {
    let EsRule {
        mult: es_mult,
        bypass: bp,
        eternal_life,
    } = es_rule;
    let mom_pool = if mom_eff < 1.0 {
        (state.life / (1.0 - mom_eff) - state.life).min(state.mana)
    } else {
        state.mana
    };
    if state.es > 0.0 && eternal_life {
        let take = rem.min(state.es / (1.0 - bp) / es_mult);
        state.es -= take * (1.0 - bp) * es_mult;
        *es_rem = Some(es_rem.map_or(state.es, |v| v.min(state.es)));
        rem -= take;
    } else if state.es > 0.0 && bp < 1.0 {
        let mom_eb = if bp > 0.0 {
            ((mom_pool + state.life) / bp * es_mult - (mom_pool + state.life)).min(state.es)
        } else {
            state.es
        };
        let take = (rem * (1.0 - bp)).min(mom_eb / es_mult);
        let left = mom_eb - take * es_mult;
        *es_rem = Some(es_rem.map_or(left, |v| v.min(left)));
        state.es -= take * es_mult;
        rem -= take;
    }
    if mom_eff > 0.0 && state.mana > 0.0 {
        let take = (rem * mom_eff).min(mom_pool);
        let left = mom_pool - take;
        *mom_rem = Some(mom_rem.map_or(left, |v| v.min(left)));
        state.mana -= take;
        rem -= take;
    } else {
        *mom_rem = Some(0.0);
    }
    if state.life > 0.0 {
        let take = rem.min(state.life);
        state.life -= take;
        rem -= take;
    }
    rem
}

/// Simulates one hit reducing ES (Chaos -> Phys), `MoM` Mana, and Life (`reducePoolsByDamage`).
fn reduce_pools_one_hit(
    state: &mut HitState,
    pools: PoolInfo,
    taken: &[f64; TYPE_COUNT],
    mom: &[f64; TYPE_COUNT],
    bypass: &[f64; TYPE_COUNT],
) -> HitOutcome {
    let mut overkill = 0.0;
    let mut es_rem = None;
    let mut mom_rem = None;
    for idx in (0..TYPE_COUNT).rev() {
        let rem = taken[idx];
        if rem <= 0.0 {
            continue;
        }
        let es_mult = if idx == 4 { pools.chaos_double } else { 1.0 };
        overkill += absorb_one_type(
            state,
            rem,
            EsRule {
                mult: es_mult,
                bypass: bypass[idx],
                eternal_life: pools.eternal_life,
            },
            mom[idx],
            &mut es_rem,
            &mut mom_rem,
        );
    }
    let hit_pool_remaining = (state.life + es_rem.unwrap_or(0.0) + mom_rem.unwrap_or(0.0)).floor();
    HitOutcome {
        overkill,
        hit_pool_remaining,
    }
}

struct HitParams {
    pools: PoolInfo,
    mom: [f64; TYPE_COUNT],
    bypass: [f64; TYPE_COUNT],
    max_damage: f64,
    max_iterations: usize,
    speed_up: f64,
}

fn next_accel_mult(
    params: &HitParams,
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

fn hits_to_die_rec(
    params: &HitParams,
    taken: &[f64; TYPE_COUNT],
    cycles: f64,
    iterations: &mut usize,
    mut recoupable: Option<&mut [f64; TYPE_COUNT]>,
) -> f64 {
    let total_in: f64 = taken.iter().sum();
    if total_in <= 0.0 {
        return f64::INFINITY;
    }
    let mut state = HitState {
        es: params.pools.shield,
        mana: params.pools.mana,
        life: params.pools.life,
    };
    let mut num_hits = 0.0;
    let mut iter_mult = 1.0;
    let mut cycles_ran = false;
    let mut last_overkill = 0.0;
    while state.life > 0.0 && *iterations < params.max_iterations {
        *iterations += 1;
        let hit_dmg = taken.map(|d| d * iter_mult);
        if let Some(sums) = recoupable.as_deref_mut() {
            for (sum, dmg) in sums.iter_mut().zip(hit_dmg) {
                *sum += dmg;
            }
        }
        last_overkill = reduce_pools_one_hit(
            &mut state,
            params.pools,
            &hit_dmg,
            &params.mom,
            &params.bypass,
        )
        .overkill;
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
    pools: PoolInfo,
    taken: &[f64; TYPE_COUNT],
) -> f64 {
    hits_to_die(env, out, pools, taken, None)
}

/// Like [`number_of_hits_to_die`], and adds the damage of every simulated hit to `recoupable`
/// (`TrackRecoupable` upstream). Tracking limits the speed-up to 4.
pub(super) fn number_of_hits_to_die_tracked(
    env: &Env,
    out: &CalcOutput,
    pools: PoolInfo,
    taken: &[f64; TYPE_COUNT],
    recoupable: &mut [f64; TYPE_COUNT],
) -> f64 {
    hits_to_die(env, out, pools, taken, Some(recoupable))
}

fn hits_to_die(
    env: &Env,
    out: &CalcOutput,
    pools: PoolInfo,
    taken: &[f64; TYPE_COUNT],
    recoupable: Option<&mut [f64; TYPE_COUNT]>,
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
    let max_iterations = env
        .misc("ehpCalcMaxIterationsToCalc", 50.0)
        .clamp(1.0, 1000.0) as usize;
    let params = HitParams {
        pools,
        mom,
        bypass,
        max_damage: env.misc("ehpCalcMaxDamage", 1e8),
        max_iterations,
        speed_up: if recoupable.is_some() {
            4.0
        } else {
            env.misc("ehpCalcSpeedUp", 8.0).max(1.0)
        },
    };
    let mut iterations = 0;
    hits_to_die_rec(&params, taken, 1.0, &mut iterations, recoupable)
}
