//! Mutable pool state tracked across hits during EHP drain simulation.

use crate::calc::breakdown::calcs::defence::drains::ResourceLoss;
use crate::calc::defence::pools::PoolSpec;

/// Tracking options and outputs for EHP pool drain simulation.
pub(in crate::calc::defence) struct DrainResult {
    pub(in crate::calc::defence) num_hits: f64,
    pub(in crate::calc::defence) recoupable: [f64; 5],
    pub(in crate::calc::defence) life_loss_over_time: f64,
    pub(in crate::calc::defence) life_below_half_loss_over_time: f64,
}

#[derive(Clone)]
pub(in crate::calc::defence) struct PoolState {
    pub(in crate::calc::defence) aegis_shared: f64,
    pub(in crate::calc::defence) aegis_ele: f64,
    pub(in crate::calc::defence) aegis_typed: [f64; 5],
    pub(in crate::calc::defence) guard_shared: f64,
    pub(in crate::calc::defence) guard_typed: [f64; 5],
    pub(in crate::calc::defence) ward: f64,
    pub(in crate::calc::defence) ward_active_chance: f64,
    pub(in crate::calc::defence) ally_remaining: Vec<f64>,
    pub(in crate::calc::defence) es: f64,
    pub(in crate::calc::defence) mana: f64,
    pub(in crate::calc::defence) life: f64,
    pub(in crate::calc::defence) overkill: f64,
    pub(in crate::calc::defence) hit_pool_remaining: f64,
    pub(in crate::calc::defence) recoupable: [f64; 5],
    pub(in crate::calc::defence) life_loss_over_time: f64,
    pub(in crate::calc::defence) life_below_half_loss_over_time: f64,
    /// Resources that each damage type of the last hit drained.
    pub(in crate::calc::defence) lost: [ResourceLoss; 5],
}

impl PoolState {
    pub(in crate::calc::defence) fn from_spec(spec: &PoolSpec) -> Self {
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
            lost: Default::default(),
        }
    }

    pub(in crate::calc::defence) fn clamp_non_negative(&mut self) {
        self.ward = self.ward.max(0.0);
        self.es = self.es.max(0.0);
        self.mana = self.mana.max(0.0);
        self.life = self.life.max(0.0);
        self.overkill = 0.0;
    }
}
