//! Lines about damage and its effects on enemies.

mod ailments;
mod arrows;
mod bleed_poison;
mod control;
mod conversion;
mod critical_strikes;
mod damage;
mod elemental_ailments;
mod explosions;
mod exposure;
mod penetration;
mod projectiles;

use super::Special;

pub(super) static TABLES: &[&[Special]] = &[
    ailments::AILMENTS,
    arrows::ARROWS,
    bleed_poison::BLEED_POISON,
    control::CONTROL,
    conversion::CONVERSION,
    critical_strikes::CRITICAL_STRIKES,
    damage::DAMAGE,
    elemental_ailments::ELEMENTAL_AILMENTS,
    explosions::EXPLOSIONS,
    exposure::EXPOSURE,
    penetration::PENETRATION,
    projectiles::PROJECTILES,
];
