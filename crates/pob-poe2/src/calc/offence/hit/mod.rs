//! Hit pass evaluation, stats, leech, and modifier breakdown.

mod breakdown;
pub(in crate::calc::offence) mod crit;
pub(in crate::calc::offence) mod damage_effects;
pub(super) mod evaluate;
pub(in crate::calc::offence) mod hit_damage;
mod leech;
pub(super) mod stats;
