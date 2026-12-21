//! Hit pass evaluation, stats, leech, modifier breakdown, and modifier queries.

mod breakdown;
pub(in crate::calc::offense) mod chance;
pub(in crate::calc::offense) mod crit;
mod cull;
pub(in crate::calc::offense) mod damage_effects;
pub(super) mod evaluate;
pub(super) mod hands;
pub(in crate::calc::offense) mod hit_damage;
mod leech;
mod mod_queries;
pub(in crate::calc) mod pvp;
mod self_hit;
mod skill_state;
pub(super) mod stats;

pub(in crate::calc) use crit::CritChanceParts;
pub(in crate::calc) use damage_effects::{DamageEffects, damage_effects};
pub(in crate::calc) use hit_damage::{damage_store, unscaled_damage};
