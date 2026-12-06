//! Reduction of the pools of a character by one hit (`calcs.reducePoolsByDamage`).

use super::TYPE_COUNT;
use super::life_loss::{LifeLoss, LifeLossRule};
use super::pools::PoolInfo;

/// Pools of the character while hits reduce them.
pub(super) struct HitState {
    pub es: f64,
    pub mana: f64,
    pub life: f64,
    pub ward: f64,
    /// Remaining life of the companions that take damage before the player.
    pub companion: f64,
    pub life_loss: LifeLoss,
}

impl HitState {
    pub(super) fn new(pools: PoolInfo) -> Self {
        Self {
            es: pools.shield,
            mana: pools.mana,
            life: pools.life,
            ward: pools.ward,
            companion: pools.companion.life,
            life_loss: LifeLoss::default(),
        }
    }

    pub(super) fn gain(&mut self, pools: PoolInfo, gain: [f64; 4], count: f64, cap: f64) {
        let [life, mana, shield, ward] = gain;
        self.life = (self.life + life * count).min(pools.life * cap);
        self.mana = (self.mana + mana * count).min(pools.mana * cap);
        self.es = (self.es + shield * count).min(pools.shield * cap);
        self.ward = (self.ward + ward * count).min(pools.ward * cap);
    }
}

pub(super) struct HitOutcome {
    pub overkill: f64,
    pub hit_pool_remaining: f64,
    /// Damage remaining after companion absorption, which feeds player recoup
    /// (`CalcDefence.lua:542-553`).
    pub recoupable: [f64; TYPE_COUNT],
}

/// Energy Shield multiplier and bypass share applying to one damage type.
#[derive(Clone, Copy)]
struct EsRule {
    mult: f64,
    bypass: f64,
    eternal_life: bool,
    life_loss: Option<LifeLossRule>,
}

/// Smallest pool value that remains after the damage types that the hit reduced so far.
#[derive(Default)]
struct PoolRemainders {
    es: Option<f64>,
    mana: Option<f64>,
}

fn keep_smaller(slot: &mut Option<f64>, value: f64) {
    *slot = Some(slot.map_or(value, |v| v.min(value)));
}

/// Takes the damage that Energy Shield absorbs. `life_pool` and `mom_pool` limit the bypassed part.
fn absorb_energy_shield(
    state: &mut HitState,
    rem: f64,
    rule: EsRule,
    (life_pool, mom_pool): (f64, f64),
    left: &mut PoolRemainders,
) -> f64 {
    let EsRule {
        mult,
        bypass,
        eternal_life,
        ..
    } = rule;
    if state.es > 0.0 && eternal_life {
        let take = rem.min(state.es / (1.0 - bypass) / mult);
        state.es -= take * (1.0 - bypass) * mult;
        keep_smaller(&mut left.es, state.es);
        return rem - take;
    }
    if state.es <= 0.0 || bypass >= 1.0 {
        return rem;
    }
    let pool = if bypass > 0.0 {
        ((mom_pool + life_pool) / bypass * mult - (mom_pool + life_pool)).min(state.es)
    } else {
        state.es
    };
    let take = (rem * (1.0 - bypass)).min(pool / mult);
    keep_smaller(&mut left.es, pool - take * mult);
    state.es -= take * mult;
    rem - take
}

/// Spends life down to one, then Ward, then the last life point.
fn absorb_life(state: &mut HitState, mut rem: f64, life_loss: Option<LifeLossRule>) -> f64 {
    let mut overkill = 0.0;
    if let Some(rule) = life_loss {
        overkill = rule.apply(&mut state.life, &mut state.life_loss, &mut rem);
    }
    // Upstream leaves one life point for the last step. The order matters for the rounding of the
    // remaining life, which decides whether another hit follows.
    if state.life > 0.0 {
        let take = rem.min(state.life - 1.0);
        state.life -= take;
        rem -= take;
        let ward_taken = rem.min(state.ward);
        state.ward -= ward_taken;
        rem -= ward_taken;
        if rem > 0.0 {
            let take = rem.min(state.life);
            state.life -= take;
            rem -= take;
        }
    }
    rem + overkill
}

fn absorb_one_type(
    state: &mut HitState,
    rem: f64,
    es_rule: EsRule,
    mom_eff: f64,
    left: &mut PoolRemainders,
) -> f64 {
    let life_pool = es_rule
        .life_loss
        .map_or(state.life, |rule| rule.hit_pool(state.life));
    let mom_pool = if mom_eff < 1.0 {
        (life_pool / (1.0 - mom_eff) - life_pool).min(state.mana)
    } else {
        state.mana
    };
    let mut rem = absorb_energy_shield(state, rem, es_rule, (life_pool, mom_pool), left);
    if mom_eff > 0.0 && state.mana > 0.0 {
        let take = (rem * mom_eff).min(mom_pool);
        keep_smaller(&mut left.mana, mom_pool - take);
        state.mana -= take;
        rem -= take;
    } else {
        left.mana = Some(0.0);
    }
    absorb_life(state, rem, es_rule.life_loss)
}

/// Companions take their share of each damage type, in type order, before the player
/// (`CalcDefence.lua:539-551`).
fn take_from_companion(
    state: &mut HitState,
    percent: f64,
    taken: &[f64; TYPE_COUNT],
) -> [f64; TYPE_COUNT] {
    taken.map(|damage| {
        if damage <= 0.0 || state.companion <= 0.0 {
            return damage;
        }
        let ally_damage = (damage * percent).min(state.companion);
        state.companion -= ally_damage;
        damage - ally_damage
    })
}

/// Simulates one hit reducing ES (Chaos -> Phys), `MoM` Mana, and Life (`reducePoolsByDamage`).
pub(super) fn reduce_pools_one_hit(
    state: &mut HitState,
    pools: PoolInfo,
    taken: &[f64; TYPE_COUNT],
    mom: &[f64; TYPE_COUNT],
    bypass: &[f64; TYPE_COUNT],
) -> HitOutcome {
    let mut overkill = 0.0;
    let mut left = PoolRemainders::default();
    let taken = take_from_companion(state, pools.companion.percent, taken);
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
                life_loss: pools.life_loss,
            },
            mom[idx],
            &mut left,
        );
    }
    let life_pool = pools
        .life_loss
        .map_or(state.life, |rule| rule.hit_pool(state.life));
    let hit_pool_remaining =
        (life_pool + left.es.unwrap_or(0.0) + left.mana.unwrap_or(0.0) + state.ward).floor();
    HitOutcome {
        overkill,
        hit_pool_remaining,
        recoupable: taken,
    }
}
