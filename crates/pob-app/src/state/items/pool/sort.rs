//! Persistent item list sorting matching upstream `ItemsTabClass:SortItemList`.

use std::collections::HashMap;

use pob_core::Game;
use pob_core::build_xml::{BuildDocument, RawItem};
use pob_data_gen::game_data::GameDataBundle;

use super::slots::equip_slots;
use crate::AppError;
use crate::state::AppState;
use crate::state::base_items::default_slot_for_base;
use crate::state::items::craft::identity::{
    item_class_from_text, raw_base_name, resolve_base, resolve_item_type,
};
use crate::state::items::item_craft_state_with_data;

fn slot_rank(slots: &[&str], slot: &str) -> Option<usize> {
    slots.iter().position(|candidate| *candidate == slot)
}

fn primary_slot_rank(
    game: Game,
    slots: &[&str],
    item: &RawItem,
    data: Option<&GameDataBundle>,
) -> usize {
    let base_name = raw_base_name(&item.text);
    let item_class = item_class_from_text(&item.text);
    let item_type = resolve_item_type(game, &base_name, item_class, &item.text, data);
    let base = data.and_then(|bundle| resolve_base(&base_name, bundle));
    let primary = item_type
        .as_deref()
        .and_then(|kind| default_slot_for_base(kind, base));
    primary
        .and_then(|slot| slot_rank(slots, slot))
        .unwrap_or(usize::MAX)
}

/// First equipped slot rank and item set rank for `item_id` (matching upstream
/// `GetEquippedSlotForItem` + `SortItemList`: active set first, then other sets in order).
fn equipped_rank(doc: &BuildDocument, slots: &[&str], item_id: u32) -> (usize, usize) {
    let active_index = doc
        .item_sets
        .iter()
        .position(|set| set.id == doc.active_item_set);
    for (slot_idx, slot_name) in slots.iter().enumerate() {
        if let Some(active) = active_index.and_then(|idx| doc.item_sets.get(idx))
            && active
                .slots
                .iter()
                .any(|entry| entry.name == *slot_name && entry.item_id == item_id)
        {
            return (slot_idx, 0);
        }
        for (set_idx, set) in doc.item_sets.iter().enumerate() {
            if Some(set_idx) != active_index
                && set
                    .slots
                    .iter()
                    .any(|entry| entry.name == *slot_name && entry.item_id == item_id)
            {
                return (slot_idx, set_idx + 1);
            }
        }
    }
    (usize::MAX, usize::MAX)
}

fn item_sort_name(game: Game, item: &RawItem, data: Option<&GameDataBundle>) -> String {
    let craft = item_craft_state_with_data(game, item, data);
    if craft.name.is_empty() || craft.name == craft.base_name {
        craft.base_name
    } else {
        format!("{}, {}", craft.name, craft.base_name)
    }
}

fn build_sort_keys(
    doc: &BuildDocument,
    data: Option<&GameDataBundle>,
) -> HashMap<u32, (usize, usize, usize, String)> {
    let game = doc.game;
    let slots = equip_slots(game);
    doc.items
        .iter()
        .map(|item| {
            let prim = primary_slot_rank(game, slots, item, data);
            let (eq_slot, eq_set) = equipped_rank(doc, slots, item.id);
            (
                item.id,
                (prim, eq_slot, eq_set, item_sort_name(game, item, data)),
            )
        })
        .collect()
}

impl AppState {
    /// Sorts the build's item list by primary slot, equipped status/slot/set, and item name,
    /// matching upstream `ItemsTab:SortItemList`. Records an undo step.
    ///
    /// # Errors
    ///
    /// Returns an error if no build is imported.
    pub fn sort_item_list(&mut self) -> Result<(), AppError> {
        let keys = {
            let doc = self.active_build_ref()?;
            let data = self.bundle(doc.game).map(|bundle| &bundle.data);
            build_sort_keys(doc, data)
        };
        self.recorded(|state| {
            let doc = state.active_build_mut()?;
            doc.items
                .sort_by(|left, right| keys.get(&left.id).cmp(&keys.get(&right.id)));
            Ok(())
        })
    }
}
