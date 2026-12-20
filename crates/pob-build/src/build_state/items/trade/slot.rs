//! The place of the item of a trade search, and the calculation with an item there
//! (`calcFunc({ repSlotName, repItem })`).

use pob_core::build_xml::{BuildDocument, RawItem};
use pob_poe1::calc::ReplacedJewel;

use super::unique::TradeUnique;
use crate::build_state::edit::not_found;
use crate::build_state::items::assign_item_slot;
use crate::evaluate::evaluate_with_replaced_jewel;
use crate::{BuildError, GameData, UnifiedCalcOutput, active_spec, evaluate_build};

/// Where the item of a trade search goes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TradeSlot {
    /// An equipment slot, such as `Helmet`, `Ring 2`, or a socket of an item.
    Slot(String),
    /// A jewel socket of the passive tree, by node ID.
    Socket(u32),
}

/// What a trade search looks for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TradeTarget {
    /// An item for a slot or a jewel socket.
    Slot(TradeSlot),
    /// A unique item that the search rates in its own place (upstream "Other trades").
    Unique(TradeUnique),
}

/// Calculates `doc` with `item` in `slot`. `item` must not be in `doc`.
pub(super) fn evaluate_in_slot(
    doc: &BuildDocument,
    game_data: &GameData,
    slot: &TradeSlot,
    item: &RawItem,
) -> Result<UnifiedCalcOutput, BuildError> {
    match slot {
        TradeSlot::Slot(name) => {
            let mut doc = doc.clone();
            doc.items.push(item.clone());
            assign_item_slot(&mut doc, name, item.id);
            evaluate_build(&doc, game_data)
        }
        TradeSlot::Socket(socket) => {
            active_spec(doc).ok_or_else(|| not_found("tree spec"))?;
            let jewel = ReplacedJewel {
                socket: *socket,
                item,
            };
            evaluate_with_replaced_jewel(doc, game_data, jewel)
        }
    }
}
