//! The stat changes of "Equip" of a compared item, which upstream `CompareTab:DrawItems` shows on
//! hover of the button.

use pob_core::build_xml::RawItem;
use pob_poe1::calc::ReplacedJewel;

use super::copy::{ComparedItemPlace, compared_item};
use crate::build_state::edit::not_found;
use crate::build_state::items::{assign_item_slot, next_item_id};
use crate::evaluate::{active_spec, evaluate_with_replaced_jewel, stat_deltas};
use crate::{BuildError, BuildState, ItemDiffPreview, evaluate_build};

impl BuildState {
    /// The stat changes of the active build when it equips the item at `place` of the compared
    /// build at `index`. In a jewel socket, the jewel changes the items only, and the build
    /// allocates the socket first if it does not (`calcFunc({ repSlotName, repItem, addNodes })`).
    ///
    /// # Errors
    ///
    /// Returns an error if no build is active, the game data is not loaded, there is no compared
    /// build at `index`, the compared build has no item at `place`, or a calculation fails.
    pub fn preview_compared_item(
        &self,
        index: usize,
        place: &ComparedItemPlace,
    ) -> Result<ItemDiffPreview, BuildError> {
        let doc = self.active_build_ref()?;
        let game_data = self
            .game_data(doc.game)
            .ok_or(BuildError::GameDataNotLoaded(doc.game))?;
        let compared = self.compared_build(index)?.active_build_ref()?;
        let item = RawItem {
            id: next_item_id(doc),
            ..compared_item(compared, place)
                .cloned()
                .ok_or_else(|| not_found("item of the compared build"))?
        };
        let before = evaluate_build(doc, game_data)?;
        let (after, slot) = match place {
            ComparedItemPlace::Slot(slot) => {
                let mut after_doc = doc.clone();
                after_doc.items.push(item.clone());
                assign_item_slot(&mut after_doc, slot, item.id);
                (evaluate_build(&after_doc, game_data)?, slot.clone())
            }
            ComparedItemPlace::Socket(socket) => {
                active_spec(doc).ok_or_else(|| not_found("tree spec"))?;
                let jewel = ReplacedJewel {
                    socket: *socket,
                    item: &item,
                };
                let after = evaluate_with_replaced_jewel(doc, game_data, jewel)?;
                (after, format!("Jewel {socket}"))
            }
        };
        Ok(ItemDiffPreview {
            slot,
            deltas: stat_deltas(&game_data.display, &before, &after),
        })
    }
}
