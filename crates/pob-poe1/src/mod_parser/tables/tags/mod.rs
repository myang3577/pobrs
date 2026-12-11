//! Phrases that gate or scale a modifier (`modTagList`).

mod actions;
mod combat;
mod effects;
mod enemy;
mod equipment;
mod multipliers;
mod player;
mod stats;

use super::super::parse::PartEntry;

pub(in crate::mod_parser) static TAG_TABLES: &[&[PartEntry]] = &[
    actions::ACTIONS,
    combat::COMBAT,
    effects::EFFECTS,
    enemy::ENEMY,
    equipment::EQUIPMENT,
    multipliers::MULTIPLIERS,
    player::PLAYER,
    stats::STATS,
];
