//! Hit pools, maximum hit taken, and multi-hit pool depletion (`CalcDefence.lua`).

use pob_core::mod_db::{ModStore, ModType};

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
}

pub(super) fn pools_info(env: &Env, out: &CalcOutput) -> PoolInfo {
    let c = cfg();
    let mut life = number(out, "LifeUnreserved").max(0.0);
    if life == 0.0 {
        life = number(out, "Life");
    }
    if env.db.state.conditions.get("LowLife") == Some(&true)
        || env.db.flag(&["Condition:LowLife"], &c)
    {
        life = life.min(number(out, "Life") * env.misc("LowPoolThreshold", 0.35));
    }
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
    }
}

pub(super) fn effective_pool(env: &Env, pools: PoolInfo, kind_idx: usize) -> f64 {
    let c = cfg();
    let name = TYPE_NAMES[kind_idx];
    let shared_mom = env
        .db
        .sum(ModType::Base, &["DamageTakenFromManaBeforeLife"], &c);
    let own_mom = env.db.sum(
        ModType::Base,
        &[&format!("{name}DamageTakenFromManaBeforeLife")],
        &c,
    );
    let mom = (shared_mom + own_mom).clamp(0.0, 100.0) / 100.0;
    let mut pool = pools.life;
    if mom >= 1.0 {
        pool += pools.mana;
    } else if mom > 0.0 {
        let protected = pools.mana * (1.0 - mom) / mom;
        pool = (pools.life - protected).max(0.0) + pools.life.min(protected) / (1.0 - mom);
    }
    let bypass = (env
        .db
        .sum(ModType::Base, &[&format!("{name}EnergyShieldBypass")], &c)
        / 100.0)
        .clamp(0.0, 1.0);
    let mult = if kind_idx == 4 {
        pools.chaos_double
    } else {
        1.0
    };
    if bypass >= 1.0 {
        pool
    } else if bypass > 0.0 {
        let protected = pools.shield / (1.0 - bypass) * bypass / mult;
        (pool - protected).max(0.0) + pool.min(protected) / bypass
    } else {
        pool + pools.shield / mult
    }
}

/// Solves single-type quadratic max hit when all damage maps to one target without smoothing.
fn solve_single_max_hit(mit: Mitigation, pool: f64) -> Option<f64> {
    let kept = (1.0 - (mit.flat_reduction - mit.overwhelm) / 100.0).max(0.0);
    let dr_kept = 1.0 - mit.total_dr / 100.0;
    let max_dr_kept = 1.0 - mit.max_reduction / 100.0;
    if mit.taken <= 0.0 || mit.resist_mult <= 0.0 || dr_kept <= 0.0 {
        return None;
    }
    let after_taken = pool / mit.taken / mit.resist_mult;
    if mit.applied_armour <= 0.0 {
        let val = (after_taken / dr_kept).round();
        return val.is_finite().then_some(val);
    }
    let a = ARMOUR_RATIO * kept;
    if a <= 0.0 || max_dr_kept <= 0.0 {
        return None;
    }
    let b = mit.applied_armour * kept - mit.applied_armour - after_taken * ARMOUR_RATIO;
    let c = -after_taken * mit.applied_armour;
    let raw = ((b * b - 4.0 * a * c).max(0.0).sqrt() - b) / (2.0 * a);
    let most = after_taken / max_dr_kept;
    let val = raw.min(most).max(after_taken).floor();
    val.is_finite().then_some(val)
}

/// Computes maximum hit taken for incoming damage type `src`, supporting `DamageTakenAs`.
pub(super) fn max_hit_for_type(
    env: &Env,
    pools: PoolInfo,
    mits: &[Mitigation; TYPE_COUNT],
    shares: &[f64; TYPE_COUNT],
    src: usize,
) -> Option<f64> {
    if (shares[src] - 1.0).abs() < 1e-9 {
        return solve_single_max_hit(mits[src], effective_pool(env, pools, src));
    }
    let pool = effective_pool(env, pools, src);
    let mut est = pool / mits[src].base_mult().max(1e-9);
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "Clamped to small positive pass count."
    )]
    let passes = env.misc("maxHitSmoothingPasses", 8.0).clamp(1.0, 16.0) as usize;
    for _ in 0..passes {
        let mult: f64 = shares
            .iter()
            .enumerate()
            .filter(|(_, s)| **s > 0.0)
            .map(|(dst, s)| *s * mits[dst].mult_for_raw(est * *s))
            .sum();
        if mult <= 0.0 {
            return None;
        }
        let next = pool / mult;
        if !next.is_finite() {
            return None;
        }
        est = next;
    }
    let rounded = est.floor();
    rounded.is_finite().then_some(rounded)
}

struct HitState {
    es: f64,
    mana: f64,
    life: f64,
}

fn absorb_one_type(state: &mut HitState, mut rem: f64, es_mult: f64, bp: f64, mom_eff: f64) -> f64 {
    let mom_pool = if mom_eff < 1.0 {
        (state.life / (1.0 - mom_eff) - state.life).min(state.mana)
    } else {
        state.mana
    };
    if state.es > 0.0 && bp < 1.0 {
        let mom_eb = if bp > 0.0 {
            ((mom_pool + state.life) / bp * es_mult - (mom_pool + state.life)).min(state.es)
        } else {
            state.es
        };
        let take = (rem * (1.0 - bp)).min(mom_eb / es_mult);
        state.es -= take * es_mult;
        rem -= take;
    }
    if mom_eff > 0.0 && state.mana > 0.0 {
        let take = (rem * mom_eff).min(mom_pool);
        state.mana -= take;
        rem -= take;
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
) -> f64 {
    let mut overkill = 0.0;
    for idx in (0..TYPE_COUNT).rev() {
        let rem = taken[idx];
        if rem <= 0.0 {
            continue;
        }
        let es_mult = if idx == 4 { pools.chaos_double } else { 1.0 };
        overkill += absorb_one_type(state, rem, es_mult, bypass[idx], mom[idx]);
    }
    overkill
}

/// Counts hits to die with exact per-hit pool depletion and final overkill subtraction
/// (`numberOfHitsToDie` upstream).
pub(super) fn number_of_hits_to_die(env: &Env, pools: PoolInfo, taken: &[f64; TYPE_COUNT]) -> f64 {
    let total_dmg: f64 = taken.iter().sum();
    if total_dmg <= 0.0 {
        return f64::INFINITY;
    }
    let c = cfg();
    let mom_base = env
        .db
        .sum(ModType::Base, &["DamageTakenFromManaBeforeLife"], &c);
    let mut mom = [0.0; TYPE_COUNT];
    let mut bypass = [0.0; TYPE_COUNT];
    for (idx, name) in TYPE_NAMES.iter().enumerate() {
        mom[idx] = ((mom_base
            + env.db.sum(
                ModType::Base,
                &[&format!("{name}DamageTakenFromManaBeforeLife")],
                &c,
            ))
            / 100.0)
            .clamp(0.0, 1.0);
        bypass[idx] = (env
            .db
            .sum(ModType::Base, &[&format!("{name}EnergyShieldBypass")], &c)
            / 100.0)
            .clamp(0.0, 1.0);
    }
    if pools.life <= 0.0 {
        return 0.0;
    }
    let mut state = HitState {
        es: pools.shield,
        mana: pools.mana,
        life: pools.life,
    };
    let mut num_hits = 0.0;
    let batch_size = ((pools.life + pools.shield + pools.mana) / total_dmg / 8.0)
        .floor()
        .clamp(1.0, 10_000.0);
    if batch_size > 1.0 {
        let batched = taken.map(|d| d * batch_size);
        let mut trial = HitState { ..state };
        let _ = reduce_pools_one_hit(&mut trial, pools, &batched, &mom, &bypass);
        if trial.life > 0.0 {
            state = trial;
            num_hits += batch_size;
        }
    }
    for _ in 0..1000 {
        if state.life <= 0.0 {
            break;
        }
        let overkill = reduce_pools_one_hit(&mut state, pools, taken, &mom, &bypass);
        num_hits += 1.0;
        if state.life <= 0.0 {
            num_hits -= overkill / total_dmg;
            break;
        }
    }
    num_hits.max(0.0)
}
