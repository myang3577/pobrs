//! The place of the item of a trade search, and the calculation with an item there
//! (`calcFunc({ repSlotName, repItem })`).

use pob_core::build_xml::{BuildDocument, RawItem};
use pob_poe1::calc::ReplacedJewel;

use super::unique::{TradePlace, TradeUnique};
use crate::build_state::edit::{active_spec_mut, not_found};
use crate::build_state::items::{assign_item_slot, new_raw_item, next_item_id, validate_item_text};
use crate::evaluate::evaluate_with_replaced_jewel;
use crate::{BuildError, BuildState, GameData, UnifiedCalcOutput, active_spec, evaluate_build};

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

impl BuildState {
    /// Adds the item `raw_text` of a listing of a search for `target` to the build, and equips
    /// it where the search rated it, as one edit (upstream "Import Item"). A Megalomaniac goes
    /// into the jewel socket that a Watcher's Eye would take; without one it is only added.
    ///
    /// # Errors
    ///
    /// Returns an error if no build is active, the text is empty, or a socket has no tree spec.
    pub fn add_trade_item(
        &mut self,
        raw_text: &str,
        target: &TradeTarget,
    ) -> Result<u32, BuildError> {
        let text = validate_item_text(raw_text)?.to_owned();
        let slot = match target {
            TradeTarget::Slot(slot) => Some(slot.clone()),
            TradeTarget::Unique(unique) => {
                let doc = self.active_build_ref()?;
                let game_data = self
                    .game_data(doc.game)
                    .ok_or(BuildError::GameDataNotLoaded(doc.game))?;
                let place = match unique {
                    TradeUnique::Megalomaniac => TradeUnique::WatchersEye.place(doc, game_data),
                    _ => unique.place(doc, game_data),
                };
                match place {
                    Ok(TradePlace::Slot(slot)) => Some(slot),
                    Ok(TradePlace::Nodes) | Err(_) => None,
                }
            }
        };
        self.recorded(|state| {
            let doc = state.active_build_mut()?;
            let id = next_item_id(doc);
            doc.items.push(new_raw_item(id, &text));
            match &slot {
                None => {}
                Some(TradeSlot::Slot(name)) => assign_item_slot(doc, name, id),
                Some(TradeSlot::Socket(node)) => {
                    let spec = active_spec_mut(doc).ok_or_else(|| not_found("tree spec"))?;
                    spec.sockets.insert(*node, id);
                }
            }
            Ok(id)
        })
    }
}
