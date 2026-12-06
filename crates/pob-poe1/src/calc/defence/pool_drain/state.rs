//! Mutable pool state tracked across hits during EHP drain simulation.

use crate::calc::defence::pools::PoolSpec;

/// Tracking options and outputs for EHP pool drain simulation.
pub(in crate::calc::defence) struct DrainResult {
    pub(in crate::calc::defence) num_hits: f64,
    pub(in crate::calc::defence) recoupable: [f64; 5],
    pub(in crate::calc::defence) life_loss_over_time: f64,
    pub(in crate::calc::defence) life_below_half_loss_over_time: f64,
}

#[derive(Clone)]
pub(super) struct PoolState {
    pub(super) aegis_shared: f64,
    pub(super) aegis_ele: f64,
    pub(super) aegis_typed: [f64; 5],
    pub(super) guard_shared: f64,
    pub(super) guard_typed: [f64; 5],
    pub(super) ward: f64,
    pub(super) ward_active_chance: f64,
    pub(super) ally_remaining: Vec<f64>,
    pub(super) es: f64,
    pub(super) mana: f64,
    pub(super) life: f64,
    pub(super) overkill: f64,
    pub(super) hit_pool_remaining: f64,
    pub(super) recoupable: [f64; 5],
    pub(super) life_loss_over_time: f64,
    pub(super) life_below_half_loss_over_time: f64,
}

impl PoolState {
    pub(super) fn from_spec(spec: &PoolSpec) -> Self {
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

    pub(super) fn clamp_non_negative(&mut self) {
        self.ward = self.ward.max(0.0);
        self.es = self.es.max(0.0);
        self.mana = self.mana.max(0.0);
        self.life = self.life.max(0.0);
        self.overkill = 0.0;
    }
}
