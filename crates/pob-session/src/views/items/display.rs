//! The display item of the Gear page for the desktop UI.

use std::sync::Arc;

use pob_build::{
    CardCharacter, DisplayItem, GameData, ItemControlsMeta, ItemCraftState, ItemReader,
};
use pob_core::build_xml::BuildDocument;
use pob_core::item::card::ItemCard;

use super::super::{BuildView, active_by_id};

/// The item that the Gear page shows and edits (upstream `ItemsTab.displayItem`).
#[derive(Debug, Clone, PartialEq)]
pub struct DisplayItemView {
    /// ID of the display item in the item edits.
    pub id: u32,
    /// The build item that Save replaces. `None` for a new item, which Add to build adds.
    pub saved_id: Option<u32>,
    /// Slot of the active item set that holds the saved item, if any.
    pub equipped_slot: Option<String>,
    /// Raw item text.
    pub raw: String,
    /// Variant, rollable modifier, and `PoE` 2 rune socket metadata.
    pub controls: ItemControlsMeta,
    /// Structured crafting state parsed from the item text.
    pub craft_state: ItemCraftState,
}

impl DisplayItemView {
    /// Puts `display`, if any, and its computed card into `view` of `doc`.
    pub(crate) fn show(
        view: &mut BuildView,
        display: Option<&DisplayItem>,
        doc: &BuildDocument,
        game_data: Option<&Arc<GameData>>,
    ) {
        let Some(display) = display else {
            return;
        };
        let (item, card) = Self::of(display, doc, game_data);
        if let Some(mut card) = card {
            if let Some(context) = &view.item_card_context {
                context.apply(&mut card);
            }
            view.item_cards.insert(item.id, card);
        }
        view.display_item = Some(item);
    }

    /// The view of `display` in `doc`, with its computed card when the game data is loaded.
    fn of(
        display: &DisplayItem,
        doc: &BuildDocument,
        game_data: Option<&Arc<GameData>>,
    ) -> (Self, Option<ItemCard>) {
        let reader = ItemReader::new(doc.game, game_data.map(Arc::as_ref));
        let saved_id = display.saved_id(doc);
        let equipped_slot = active_by_id(&doc.item_sets, doc.active_item_set, |set| set.id)
            .and_then(|set| set.slots.iter().find(|slot| Some(slot.item_id) == saved_id))
            .map(|slot| slot.name.clone());
        let card = game_data
            .and_then(|game_data| reader.card(&display.item, game_data, CardCharacter::of(doc)));
        let view = Self {
            id: display.item.id,
            saved_id,
            equipped_slot,
            raw: display.item.text.clone(),
            controls: reader.controls(&display.item),
            craft_state: reader.craft_state(&display.item),
        };
        (view, card)
    }
}
