//! Hit pass evaluation, stats, leech, modifier breakdown, and modifier queries.

mod breakdown;
pub(in crate::calc::offence) mod chance;
pub(in crate::calc::offence) mod crit;
mod cull;
pub(in crate::calc::offence) mod damage_effects;
pub(super) mod evaluate;
pub(super) mod hands;
pub(in crate::calc::offence) mod hit_damage;
mod leech;
mod mod_queries;
pub(in crate::calc) mod pvp;
mod skill_state;
pub(super) mod stats;

pub(in crate::calc) use crit::CritChanceParts;
pub(in crate::calc) use damage_effects::{DamageEffects, damage_effects};
pub(in crate::calc) use hit_damage::damage_store;
