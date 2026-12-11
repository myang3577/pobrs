//! Conditions and multipliers.

mod enemy;
mod equipment;
mod multipliers;
mod player;
mod player_events;
mod stats;

pub(super) use enemy::ENEMY;
pub(super) use equipment::EQUIPMENT;
pub(super) use multipliers::MULTIPLIERS;
pub(super) use player::PLAYER;
pub(super) use player_events::PLAYER_EVENTS;
pub(super) use stats::STATS;

use pob_core::mod_db::ModTag;

use crate::mod_parser::modifiers::capitalize;
use crate::mod_parser::scan::Captures;
use crate::mod_parser::tags::condition;

/// The condition of `if you have a <rarity> <item> in <side> slot`.
fn item_in_side_slot(captures: &Captures) -> ModTag {
    let number = if captures.text(3) == "right" { 2 } else { 1 };
    let (rarity, item) = (capitalize(captures.text(1)), capitalize(captures.text(2)));
    condition(&format!("{rarity}ItemIn{item} {number}"))
}
