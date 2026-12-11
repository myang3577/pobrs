//! Hit pass evaluation, stats, leech, modifier breakdown, and modifier queries.

mod breakdown;
pub(in crate::calc::offence) mod crit;
pub(in crate::calc::offence) mod damage_effects;
pub(super) mod evaluate;
pub(super) mod hands;
pub(in crate::calc::offence) mod hit_damage;
mod leech;
pub(in crate::calc) mod mod_queries;
mod skill_state;
pub(super) mod stats;
