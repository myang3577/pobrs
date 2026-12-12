//! Pools through Mind over Matter and Eldritch Battery (`calcMoMEBPool`, `CalcDefence.lua:2381`).

use pob_core::mod_db::{EvalConfig, ModStore, ModType};

use super::DAMAGE_TYPES;
use crate::calc::breakdown::calcs::defence::ehp::MomPool;
use crate::calc::setup::Env;

/// Life and the mana and energy shield that Mind over Matter uses before it (`calcMoMEBPool`).
fn calc_mom_eb_pool(
    life_pool: f64,
    mom_effect: f64,
    es_bypass: f64,
    mana_unreserved: f64,
    es_cap: f64,
    eb_protects_mana: bool,
) -> MomPool {
    let life_pool = life_pool.max(0.0);
    let mana = mana_unreserved.max(0.0);
    let max_mom = if mom_effect < 1.0 && life_pool.is_finite() {
        life_pool / (1.0 - mom_effect) - life_pool
    } else {
        f64::INFINITY
    };
    let max_mana = mana.min(max_mom).floor();
    let max_es = if eb_protects_mana && es_bypass < 1.0 {
        let eb_limit = if life_pool.is_finite() {
            (life_pool + max_mana) / (1.0 - (1.0 - es_bypass) * mom_effect) - (life_pool + max_mana)
        } else {
            f64::INFINITY
        };
        es_cap
            .min(max_mom * (1.0 - es_bypass))
            .min(eb_limit)
            .floor()
    } else {
        0.0
    };
    let mana_used = (max_mom - max_es).min(max_mana).floor();
    MomPool {
        total: life_pool + mana_used + max_es,
        max_mana,
        mana: mana_used,
        energy_shield: max_es,
    }
}

pub(super) struct MomPoolInput {
    pub(super) life_hit_pool: f64,
    pub(super) es_bypass: [f64; 5],
    pub(super) min_bypass: f64,
    pub(super) mana_unreserved: f64,
    pub(super) es_cap: f64,
    pub(super) eb_protects_mana: bool,
}

/// Pools through Mind over Matter: the shares of damage taken from mana, the pool of each type,
/// and the shared pool, with their mana and energy shield.
pub(super) struct MomResult {
    pub(super) shared_mom: f64,
    pub(super) typed_mom: [f64; 5],
    pub(super) pools: [MomPool; 5],
    pub(super) shared_pool: MomPool,
    /// Types that have their own pool.
    pub(super) typed: [bool; 5],
}

pub(super) fn compute_mom_pools(
    env: &Env<'_>,
    cfg: &EvalConfig,
    input: &MomPoolInput,
) -> MomResult {
    let shared_mom = env
        .db
        .sum(ModType::Base, &["DamageTakenFromManaBeforeLife"], cfg)
        .clamp(0.0, 100.0);
    let shared_mom_pool = if shared_mom > 0.0 {
        calc_mom_eb_pool(
            input.life_hit_pool,
            shared_mom / 100.0,
            input.min_bypass / 100.0,
            input.mana_unreserved,
            input.es_cap,
            input.eb_protects_mana,
        )
    } else {
        MomPool {
            total: input.life_hit_pool,
            ..MomPool::default()
        }
    };
    let mut typed_mom = [0.0; 5];
    let mut mom_hit_pools = [shared_mom_pool; 5];
    let mut typed = [false; 5];
    for (i, kind) in DAMAGE_TYPES.iter().enumerate() {
        let own = env
            .db
            .sum(
                ModType::Base,
                &[&format!("{kind}DamageTakenFromManaBeforeLife")],
                cfg,
            )
            .clamp(0.0, 100.0 - shared_mom);
        typed_mom[i] = own;
        if own > 0.0 || (input.es_bypass[i] > input.min_bypass && shared_mom > 0.0) {
            typed[i] = true;
            mom_hit_pools[i] = calc_mom_eb_pool(
                input.life_hit_pool,
                (own + shared_mom) / 100.0,
                input.es_bypass[i] / 100.0,
                input.mana_unreserved,
                input.es_cap,
                input.eb_protects_mana,
            );
        }
    }
    MomResult {
        shared_mom,
        typed_mom,
        pools: mom_hit_pools,
        shared_pool: shared_mom_pool,
        typed,
    }
}
