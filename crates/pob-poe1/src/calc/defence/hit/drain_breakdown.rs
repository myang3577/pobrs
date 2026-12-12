//! The breakdowns of the resources that the hit of the enemy and the maximum hit drain.

use super::super::pool_drain::{PoolState, reduce_pools_by_damage};
use super::super::pools::{DAMAGE_TYPES, HitTypeInfo, PoolSpec, taken_hit_from_damage};
use crate::calc::breakdown::calcs::defence::drains::{
    self, AllyDrain, Drained, MaxHit, MaxHitPart, TypeHit,
};
use crate::calc::output::Poe1CalcOutput;

/// The pools before and after a hit.
fn drained<'a>(spec: &PoolSpec, state: &'a PoolState, out: &Poe1CalcOutput) -> Drained<'a> {
    let allies = spec
        .ally_pools
        .iter()
        .zip(&state.ally_remaining)
        .map(|(ally, remaining)| AllyDrain {
            label: ally.label,
            life: ally.life,
            remaining: *remaining,
        })
        .collect();
    Drained {
        allies,
        aegis: state.aegis_typed,
        shared_elemental_aegis: (spec.shared_ele_aegis, state.aegis_ele),
        shared_aegis: (spec.shared_aegis, state.aegis_shared),
        guard: state.guard_typed,
        shared_guard: (spec.shared_guard, state.guard_shared),
        ward: out.stat("Ward"),
        energy_shield: (spec.es_cap, state.es),
        mana: (spec.mana_unreserved, state.mana),
        life_loss: state.life_loss_over_time + state.life_below_half_loss_over_time,
        life: (spec.life_recoverable, state.life),
        overkill: state.overkill,
        lost: &state.lost,
    }
}

/// `breakdown.totalTakenHit` and `breakdown[damageType.."TakenHit"]`.
pub(super) fn taken_hit(taken_hits: [f64; 5], spec: &PoolSpec, out: &mut Poe1CalcOutput) {
    let state = reduce_pools_by_damage(None, taken_hits, spec);
    let hits = DAMAGE_TYPES.map(|kind| TypeHit {
        damage: out.stat(&format!("{kind}TakenDamage")),
        mult: out.stat(&format!("{kind}TakenHitMult")),
        taken: out.stat(&format!("{kind}TakenHit")),
    });
    let labels: Vec<_> = spec.ally_pools.iter().map(|ally| ally.label).collect();
    let pools = drained(spec, &state, out);
    if let Some(b) = out.breakdown() {
        drains::taken_hit(b, &hits, &labels, &pools);
    }
}

/// `breakdown[damageType.."MaximumHitTaken"]` of the type `from`: the hit, whether smoothing
/// approximates it, and the conversion and mitigation of each type.
pub(super) fn max_hit(
    from: usize,
    (hit, approximate): (f64, bool),
    (shift, info): (&[[f64; 5]; 5], &[HitTypeInfo; 5]),
    spec: &PoolSpec,
    out: &mut Poe1CalcOutput,
) {
    let enemy_mult = info[from].enemy_damage_mult;
    let dr_max = out.stat("DamageReductionMax");
    let incoming = hit * enemy_mult;
    let (_, mut damages) = taken_hit_from_damage(incoming, from, shift, info, dr_max);
    let mut parts = Vec::new();
    for (to, kind) in DAMAGE_TYPES.into_iter().enumerate() {
        let conversion = shift[from][to];
        if damages[to].is_nan() {
            damages[to] = 0.0;
        }
        let part = info[to].taken_flat != 0.0 && damages[to] > 0.0;
        if conversion > 0.0 || part {
            parts.push(MaxHitPart {
                kind,
                conversion,
                pool: out.stat(&format!("{kind}TotalHitPool")),
                incoming: incoming * conversion / 100.0,
                taken: damages[to],
            });
        }
    }
    let state = reduce_pools_by_damage(None, damages, spec);
    let pools = drained(spec, &state, out);
    let max = MaxHit {
        hit,
        enemy_mult,
        approximate,
    };
    if let Some(b) = out.breakdown() {
        drains::max_hit(b, DAMAGE_TYPES[from], (&max, &parts), &pools);
    }
}
