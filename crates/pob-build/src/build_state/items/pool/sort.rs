//! Persistent item list sorting matching upstream `ItemsTabClass:SortItemList`.

use std::collections::HashMap;

use pob_core::Game;
use pob_core::build_xml::{BuildDocument, RawItem};
use pob_data_gen::game_data::GameDataBundle;

use super::equipped::{OrderedSlot, first_equipped, ordered_slots};
use crate::build_state::BuildState;
use crate::build_state::base_items::default_slot_for_base;
use crate::build_state::items::craft::identity::{
    item_class_from_text, raw_base_name, resolve_base, resolve_item_type,
};
use crate::build_state::items::item_craft_state_with_data;
use crate::{BuildError, GameData};

fn primary_slot_rank(
    game: Game,
    slots: &[OrderedSlot],
    item: &RawItem,
    data: Option<&GameDataBundle>,
) -> usize {
    let base_name = raw_base_name(&item.text);
    let item_class = item_class_from_text(&item.text);
    let item_type = resolve_item_type(game, &base_name, item_class, &item.text, data);
    let base = data.and_then(|game_data| resolve_base(&base_name, game_data));
    let primary = item_type
        .as_deref()
        .and_then(|kind| default_slot_for_base(kind, base, data));
    primary
        .and_then(|primary| slots.iter().position(|slot| slot.name == primary))
        .unwrap_or(usize::MAX)
}

/// Rank of the first equipped slot and of its item set: the active item set and tree first, then
/// the other item sets in order. Unequipped items rank last.
fn equipped_rank(doc: &BuildDocument, slots: &[OrderedSlot], item_id: u32) -> (usize, usize) {
    first_equipped(doc, slots, item_id).map_or((usize::MAX, usize::MAX), |(slot, set)| {
        (slot, set.map_or(0, |index| index + 1))
    })
}

fn item_sort_name(game: Game, item: &RawItem, game_data: Option<&GameData>) -> String {
    let craft = item_craft_state_with_data(game, item, game_data);
    if craft.name.is_empty() || craft.name == craft.base_name {
        craft.base_name
    } else {
        format!("{}, {}", craft.name, craft.base_name)
    }
}

fn build_sort_keys(
    doc: &BuildDocument,
    game_data: Option<&GameData>,
) -> HashMap<u32, (usize, usize, usize, String)> {
    let game = doc.game;
    let data = game_data.map(|game_data| &game_data.data);
    let slots = ordered_slots(doc, game_data);
    doc.items
        .iter()
        .map(|item| {
            let prim = primary_slot_rank(game, &slots, item, data);
            let (eq_slot, eq_set) = equipped_rank(doc, &slots, item.id);
            (
                item.id,
                (prim, eq_slot, eq_set, item_sort_name(game, item, game_data)),
            )
        })
        .collect()
}

impl BuildState {
    /// Sorts the build's item list by primary slot, equipped status/slot/set, and item name,
    /// matching upstream `ItemsTab:SortItemList`. Records an undo step.
    ///
    /// # Errors
    ///
    /// Returns an error if no build is imported.
    pub fn sort_item_list(&mut self) -> Result<(), BuildError> {
        let keys = {
            let doc = self.active_build_ref()?;
            build_sort_keys(doc, self.game_data(doc.game))
        };
        self.recorded(|state| {
            let doc = state.active_build_mut()?;
            doc.items
                .sort_by(|left, right| keys.get(&left.id).cmp(&keys.get(&right.id)));
            Ok(())
        })
    }
}
