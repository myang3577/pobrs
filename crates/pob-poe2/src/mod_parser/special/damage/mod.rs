//! Damage, critical hits, and projectiles.

mod conversion;
mod crit;
mod explosions;
mod projectiles;
mod stun_and_culling;

pub(super) use conversion::CONVERSION;
pub(super) use crit::CRIT;
pub(super) use explosions::EXPLOSIONS;
pub(super) use projectiles::PROJECTILES;
pub(super) use stun_and_culling::STUN_AND_CULLING;
