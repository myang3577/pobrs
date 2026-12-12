//! Reduction of the pools of a character by one hit (`calcs.reducePoolsByDamage`).

use super::buffers::Buffers;
use super::life_loss::{LifeLoss, LifeLossRule};
use super::pools::PoolInfo;
use super::pools::mom_and_bypass;
use super::{Mitigation, TYPE_COUNT, TYPE_NAMES, number};
use crate::calc::breakdown::calcs::defence::drain::{self, Drain, TypeDrain};
use crate::calc::output::CalcOutput;

/// Pools of the character while hits reduce them.
pub(super) struct HitState {
    pub es: f64,
    pub mana: f64,
    pub life: f64,
    pub ward: f64,
    /// What takes damage before the player.
    pub buffers: Buffers,
    pub life_loss: LifeLoss,
}

impl HitState {
    pub(super) fn new(pools: &PoolInfo) -> Self {
        Self {
            es: pools.shield,
            mana: pools.mana,
            life: pools.life,
            ward: pools.ward,
            buffers: pools.buffers,
            life_loss: LifeLoss::default(),
        }
    }

    /// A copy of the pools.
    fn snapshot(&self) -> Self {
        Self {
            es: self.es,
            mana: self.mana,
            life: self.life,
            ward: self.ward,
            buffers: self.buffers,
            life_loss: self.life_loss,
        }
    }

    pub(super) fn gain(&mut self, pools: &PoolInfo, gain: [f64; 4], count: f64, cap: f64) {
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
    /// Damage remaining after the allies took their share, which feeds player recoup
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

/// Simulates one hit reducing ES (Chaos -> Phys), `MoM` Mana, and Life (`reducePoolsByDamage`).
pub(super) fn reduce_pools_one_hit(
    state: &mut HitState,
    pools: &PoolInfo,
    taken: &[f64; TYPE_COUNT],
    mom: &[f64; TYPE_COUNT],
    bypass: &[f64; TYPE_COUNT],
) -> HitOutcome {
    reduce(state, pools, (taken, mom, bypass), None)
}

/// The pools that one hit with the damage `taken` of each type drains, for the breakdowns.
pub(super) fn drain(
    pools: &PoolInfo,
    taken: &[f64; TYPE_COUNT],
    mom: &[f64; TYPE_COUNT],
    bypass: &[f64; TYPE_COUNT],
) -> Drain {
    let mut state = HitState::new(pools);
    let before = state.buffers.levels();
    let mut types = [TypeDrain::default(); TYPE_COUNT];
    let outcome = reduce(&mut state, pools, (taken, mom, bypass), Some(&mut types));
    let after = state.buffers.levels();
    let level = |index: usize| (before[index], after[index]);
    Drain {
        types,
        allies: std::array::from_fn(level),
        aegis: std::array::from_fn(|idx| after[3 + idx]),
        elemental_aegis: level(8),
        shared_aegis: level(9),
        guard: std::array::from_fn(|idx| after[10 + idx]),
        shared_guard: level(15),
        energy_shield: (pools.shield, state.es),
        mana: (pools.mana, state.mana),
        life: (pools.life, state.life),
        ward: (pools.ward, state.ward),
        life_loss: state.life_loss.lost_over_time + state.life_loss.below_half_lost_over_time,
        overkill: outcome.overkill,
    }
}

/// Records what the buffers took from the damage of the type `idx`.
fn buffer_drain(lost: &mut TypeDrain, idx: usize, before: &[f64; 16], after: &[f64; 16]) {
    let taken = |index: usize| before[index] - after[index];
    lost.allies = std::array::from_fn(taken);
    lost.aegis = taken(3 + idx);
    lost.elemental_aegis = taken(8);
    lost.shared_aegis = taken(9);
    lost.guard = taken(10 + idx);
    lost.shared_guard = taken(15);
}

/// Records what the pools of the player took from the damage of one type.
fn pool_drain(lost: &mut TypeDrain, before: &HitState, after: &HitState, rule: EsRule) {
    lost.energy_shield = before.es - after.es;
    if rule.eternal_life && rule.bypass < 1.0 {
        lost.eternal_life = lost.energy_shield / ((1.0 - rule.bypass) * rule.mult) * rule.bypass;
    }
    lost.mana = before.mana - after.mana;
    lost.life = before.life - after.life;
    lost.ward = before.ward - after.ward;
    let moved_later = |state: &HitState| {
        state.life_loss.lost_over_time + state.life_loss.below_half_lost_over_time
    };
    lost.life_loss = moved_later(after) - moved_later(before);
}

fn reduce(
    state: &mut HitState,
    pools: &PoolInfo,
    (taken, mom, bypass): (&[f64; TYPE_COUNT], &[f64; TYPE_COUNT], &[f64; TYPE_COUNT]),
    mut losses: Option<&mut [TypeDrain; TYPE_COUNT]>,
) -> HitOutcome {
    let mut overkill = 0.0;
    let mut left = PoolRemainders::default();
    let mut recoupable = *taken;
    let mut left_by_buffers = [0.0; TYPE_COUNT];
    for idx in (0..TYPE_COUNT).filter(|idx| taken[*idx] > 0.0) {
        let before = losses.as_ref().map(|_| state.buffers.levels());
        recoupable[idx] = state.buffers.take_by_allies(taken[idx]);
        left_by_buffers[idx] = state.buffers.take_by_skills(idx, recoupable[idx]);
        if let (Some(losses), Some(before)) = (losses.as_deref_mut(), before) {
            buffer_drain(&mut losses[idx], idx, &before, &state.buffers.levels());
        }
    }
    for idx in (0..TYPE_COUNT).rev() {
        let rem = left_by_buffers[idx];
        if rem <= 0.0 {
            continue;
        }
        let es_mult = if idx == 4 { pools.chaos_double } else { 1.0 };
        let rule = EsRule {
            mult: es_mult,
            bypass: bypass[idx],
            eternal_life: pools.eternal_life,
            life_loss: pools.life_loss,
        };
        let before = losses.as_ref().map(|_| state.snapshot());
        let type_overkill = absorb_one_type(state, rem, rule, mom[idx], &mut left);
        overkill += type_overkill;
        if let (Some(losses), Some(before)) = (losses.as_deref_mut(), before) {
            pool_drain(&mut losses[idx], &before, state, rule);
            losses[idx].overkill = type_overkill;
        }
    }
    let life_pool = pools
        .life_loss
        .map_or(state.life, |rule| rule.hit_pool(state.life));
    let hit_pool_remaining =
        (life_pool + left.es.unwrap_or(0.0) + left.mana.unwrap_or(0.0) + state.ward).floor();
    HitOutcome {
        overkill,
        hit_pool_remaining,
        recoupable,
    }
}

/// Records `breakdown.totalTakenHit` and the breakdown of the damage taken of each type.
pub(super) fn taken_hit_breakdown(out: &mut CalcOutput, pools: &PoolInfo) {
    if out.breakdown().is_none() {
        return;
    }
    let (mom, bypass) = mom_and_bypass(out);
    let taken = TYPE_NAMES.map(|name| number(out, &format!("{name}TakenHit")).max(0.0));
    let hits = std::array::from_fn(|idx| {
        let name = TYPE_NAMES[idx];
        drain::TypeHit {
            damage_type: name,
            incoming: number(out, &format!("{name}TakenDamage")),
            mult: number(out, &format!("{name}TakenHitMult")),
            taken: number(out, &format!("{name}TakenHit")),
            chaos_double: name == "Chaos" && pools.chaos_double > 1.0,
        }
    });
    let drained = drain(pools, &taken, &mom, &bypass);
    if let Some(b) = out.breakdown() {
        drain::taken_hit(b, &hits, &drained, &TYPE_NAMES);
    }
}

/// Records `breakdown[damageType.."MaximumHitTaken"]` of the maximum hit `value` of the type
/// `src`. `shares` holds the part of the hit taken as each type.
pub(super) fn max_hit_breakdown(
    out: &mut CalcOutput,
    pools: &PoolInfo,
    (mits, shares): (&[Mitigation; TYPE_COUNT], &[f64; TYPE_COUNT]),
    src: usize,
    (value, enemy_mult, approximate): (f64, f64, bool),
) {
    if out.breakdown().is_none() {
        return;
    }
    let (mom, bypass) = mom_and_bypass(out);
    let raw = value * enemy_mult;
    let mut taken = [0.0; TYPE_COUNT];
    let mut parts = Vec::new();
    // Upstream lists the types in the order of a Lua hash table.
    for dst in [1, 2, 3, 0, 4] {
        if shares[dst] > 0.0 || mits[dst].flat != 0.0 {
            let name = TYPE_NAMES[dst];
            taken[dst] = mits[dst].damage_taken(raw * shares[dst]);
            let pool = number(out, &format!("{name}TotalHitPool"));
            parts.push((name, shares[dst] * 100.0, pool, taken[dst]));
        }
    }
    let drained = drain(pools, &taken, &mom, &bypass);
    let hit = drain::MaxHit {
        damage_type: TYPE_NAMES[src],
        value,
        enemy_mult,
        approximate,
        parts,
    };
    if let Some(b) = out.breakdown() {
        drain::max_hit(b, &hit, &drained, &TYPE_NAMES);
    }
}
