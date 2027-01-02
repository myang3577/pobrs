//! Item slot, flask, preview, and item pool edits of the active build.

mod character_runes;
mod charms;
pub use charms::charm_slot_warning;
mod controls;
mod craft;
mod display;
mod forbidden;
mod item_ranking;
#[cfg(test)]
mod item_ranking_tests;
mod migrate;
mod mod_lines;
mod pool;
mod reader;
#[cfg(test)]
mod tests;
pub mod trade;

pub use character_runes::{CharacterRuneOption, CharacterRuneSlot, character_rune_slots};
pub use controls::{
    AltVariantControl, ItemControlsMeta, ItemRollableMod, VariantSlot, item_controls_meta,
};

pub(in crate::build_state) use craft::identity::variant_base_lines;
pub(in crate::build_state) use craft::rewrite_item_anoint;
pub use craft::{
    AddImplicitRequest, AffixGroupOption, AffixQuery, AffixSlotPatch, AffixTierOption, AnointPatch,
    ApplyAffixRequest, BaseAffixes, CatalystOption, ClusterNotablePlace, ClusterNotablePosition,
    ClusterPatch, ClusterSkillOption, ClusterState, CorruptItemRequest, CorruptModOption,
    CorruptMode, CorruptRollRangeEdit, CorruptRollRangeLine, CorruptSourceOptions, CrucibleNode,
    CrucibleOption, DEFAULT_AFFIX_GROUP_LIMIT, EnchantmentSkillGroup, EnchantmentSourceEntry,
    FoulbornMod, FoulbornPatch, ImplicitGroupOption, ImplicitModOption, ImplicitSourceId,
    ImplicitSourceOptions, ItemAffixPool, ItemAffixPreviews, ItemAffixSlot, ItemCorruptOptions,
    ItemCraftPatch, ItemCraftState, ItemEnchantmentCatalog, ItemImplicitOptions, SocketLimits,
    TaggedModLine, base_affixes, base_crucible_mods, base_enchantments, families_overlap,
    item_craft_state, item_craft_state_with_data, source_affixes,
};
pub use display::{DISPLAY_ITEM_ID, DisplayItem};
pub use item_ranking::{ItemRanking, ItemRankingSnapshot, RankingPlace};
pub use pool::{
    ComparedItem, EquippedSlot, ItemChange, ItemComparison, ItemComparisonSnapshot,
    belt_allows_any_flask_slot, compatible_build_item_slots, compatible_item_slots, equip_slots,
    equipment_slots, first_equipped_slots,
};
pub use reader::{CardCharacter, ItemReader};

use pob_core::Game;
use pob_core::build_xml::{BuildDocument, ItemSet, RawItem, SlotAssignment, Unmodeled};

use super::BuildState;
use super::edit::not_found;
use crate::BuildError;
use crate::import::current_item_text;

/// The active item set, creating an empty one if the build has none.
fn ensure_active_item_set_mut(doc: &mut BuildDocument) -> &mut ItemSet {
    if doc.item_sets.is_empty() {
        doc.item_sets.push(ItemSet {
            id: doc.active_item_set,
            title: None,
            weapon_set: 1,
            slots: Vec::new(),
            character_runes: Vec::new(),
            unmodeled: Unmodeled::default(),
        });
    }
    let index = doc
        .item_sets
        .iter()
        .position(|set| set.id == doc.active_item_set)
        .unwrap_or(0);
    &mut doc.item_sets[index]
}

/// The active item set, if present.
pub(crate) fn active_item_set_ref(doc: &BuildDocument) -> Option<&ItemSet> {
    let index = doc
        .item_sets
        .iter()
        .position(|set| set.id == doc.active_item_set)
        .unwrap_or(0);
    doc.item_sets.get(index)
}

/// The active item set, if present.
pub(super) fn active_item_set_mut(doc: &mut BuildDocument) -> Option<&mut ItemSet> {
    let index = doc
        .item_sets
        .iter()
        .position(|set| set.id == doc.active_item_set)
        .unwrap_or(0);
    doc.item_sets.get_mut(index)
}

/// Whether `slot` has the activation check box of a flask or a charm.
#[must_use]
pub fn is_toggleable_consumable_slot(game: Game, slot: &str) -> bool {
    match game {
        Game::Poe1 => matches!(
            slot,
            "Flask 1" | "Flask 2" | "Flask 3" | "Flask 4" | "Flask 5"
        ),
        Game::Poe2 => matches!(slot, "Flask 1" | "Flask 2") || charms::CHARM_SLOTS.contains(&slot),
    }
}

fn trimmed_lines(text: &str) -> Vec<&str> {
    text.lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .collect()
}

fn is_variant_line(line: &str) -> bool {
    [
        "Variant:",
        "Selected Variant:",
        "Has Alt Variant",
        "Alt Variant",
        "Selected Alt Variant",
        "Base Variant:",
        "Selected Base Variant:",
        "Version:",
        "Selected Version:",
        "Selected Variant Group:",
    ]
    .iter()
    .any(|prefix| line.starts_with(prefix))
}

fn is_structural_line(line: &str) -> bool {
    line == "--------" || line.starts_with("Implicits:")
}

/// The lines that can hold mod line indexes. Variant header lines are not mod lines, so changing
/// them moves no mod range ID.
fn non_variant_lines(text: &str) -> Vec<&str> {
    let mut lines = trimmed_lines(text);
    lines.retain(|line| !is_variant_line(line));
    lines
}

fn mod_line_structure_preserved(old_text: &str, new_text: &str) -> bool {
    let old_lines = non_variant_lines(old_text);
    let new_lines = non_variant_lines(new_text);
    if old_lines.len() != new_lines.len() {
        return false;
    }
    for (idx, (&old_line, &new_line)) in old_lines.iter().zip(&new_lines).enumerate() {
        if old_line != new_line {
            if is_structural_line(old_line) || is_structural_line(new_line) {
                return false;
            }
            if old_lines
                .iter()
                .enumerate()
                .any(|(j, &other)| j != idx && other == new_line)
            {
                return false;
            }
        }
    }
    true
}

fn variant_lines_changed(old_text: &str, new_text: &str) -> bool {
    let old_variants: Vec<&str> = trimmed_lines(old_text)
        .into_iter()
        .filter(|line| is_variant_line(line))
        .collect();
    let new_variants: Vec<&str> = trimmed_lines(new_text)
        .into_iter()
        .filter(|line| is_variant_line(line))
        .collect();
    old_variants != new_variants
}

pub(super) fn validate_item_text(raw_text: &str) -> Result<&str, BuildError> {
    let trimmed_text = raw_text.trim();
    if trimmed_text.is_empty() {
        return Err(BuildError::InvalidInput("item text is empty".to_owned()));
    }
    Ok(trimmed_text)
}

pub(in crate::build_state) fn next_item_id(doc: &BuildDocument) -> u32 {
    doc.items
        .iter()
        .map(|item| item.id)
        .max()
        .unwrap_or(0)
        .saturating_add(1)
}

pub(in crate::build_state) fn new_raw_item(id: u32, text: &str) -> RawItem {
    RawItem {
        id,
        text: text.to_owned(),
        ..RawItem::default()
    }
}

pub(super) fn equip_item_in_doc(doc: &mut BuildDocument, slot: &str, text: &str) -> u32 {
    let next_id = next_item_id(doc);
    doc.items.push(new_raw_item(next_id, text));
    assign_item_slot(doc, slot, next_id);
    next_id
}

pub(in crate::build_state) fn assign_item_slot(doc: &mut BuildDocument, slot: &str, item_id: u32) {
    let set = ensure_active_item_set_mut(doc);
    if let Some(existing) = set.slots.iter_mut().find(|s| s.name == slot) {
        existing.item_id = item_id;
        existing.active = true;
    } else {
        set.slots.push(SlotAssignment {
            name: slot.to_owned(),
            item_id,
            active: true,
            unmodeled: Unmodeled::default(),
        });
    }
}

pub(super) fn apply_item_text_update(item: &mut RawItem, trimmed_text: &str) {
    if !mod_line_structure_preserved(&item.text, trimmed_text) {
        item.mod_ranges.clear();
    }
    if variant_lines_changed(&item.text, trimmed_text) {
        item.variant = None;
        item.variant_alt = None;
        item.variant_alt2 = None;
        item.variant_alt3 = None;
        item.variant_alt4 = None;
        item.variant_alt5 = None;
    }
    trimmed_text.clone_into(&mut item.text);
}

pub(super) fn update_equipped_item_in_doc(
    doc: &mut BuildDocument,
    slot: &str,
    trimmed_text: &str,
) -> Result<(), BuildError> {
    let item_id = active_item_set_mut(doc)
        .and_then(|set| set.slots.iter().find(|s| s.name == slot))
        .map(|s| s.item_id)
        .filter(|&id| id != 0)
        .ok_or_else(|| not_found(format_args!("equipped item in slot {slot}")))?;
    let item = doc
        .items
        .iter_mut()
        .find(|item| item.id == item_id)
        .ok_or_else(|| not_found(format_args!("item {item_id}")))?;
    apply_item_text_update(item, trimmed_text);
    Ok(())
}

impl BuildState {
    /// Trims item text that the user enters and gives it the 1.0 names of renamed bases, as
    /// upstream writes an item after it parses it.
    pub(super) fn entered_item_text(&self, raw_text: &str) -> Result<String, BuildError> {
        let trimmed_text = validate_item_text(raw_text)?;
        let game = self.active_build_ref()?.game;
        let data = self.game_data(game).map(|game_data| &game_data.data);
        Ok(current_item_text(game, trimmed_text, data).into_owned())
    }

    /// The trimmed slot and the entered item text (see [`Self::entered_item_text`]).
    pub(super) fn entered_slot_and_text<'s>(
        &self,
        slot: &'s str,
        raw_text: &str,
    ) -> Result<(&'s str, String), BuildError> {
        let trimmed_slot = slot.trim();
        if trimmed_slot.is_empty() {
            return Err(BuildError::InvalidInput("item slot is empty".to_owned()));
        }
        Ok((trimmed_slot, self.entered_item_text(raw_text)?))
    }

    /// Adds a custom item from raw text and equips it into `slot` in the active item set.
    ///
    /// # Errors
    ///
    /// Returns an error if no build is imported or `slot` or `raw_text` is empty.
    pub fn equip_custom_item(&mut self, slot: &str, raw_text: &str) -> Result<(), BuildError> {
        self.recorded(|state| {
            let (trimmed_slot, trimmed_text) = state.entered_slot_and_text(slot, raw_text)?;
            let doc = state.active_build_ref()?;
            pool::validate_item_slot(
                doc,
                trimmed_slot,
                &new_raw_item(0, &trimmed_text),
                state.game_data(doc.game),
            )?;
            let doc = state.active_build_mut()?;
            equip_item_in_doc(doc, trimmed_slot, &trimmed_text);
            Ok(())
        })
    }

    /// Updates the raw text of the item currently equipped in `slot` in place.
    ///
    /// Preserves the item's `id`, keeps `mod_ranges` when modifier line structure is unchanged, and
    /// keeps `variant*` selections when variant lines are unchanged.
    ///
    /// # Errors
    ///
    /// Returns an error if no build is imported, `slot` or `raw_text` is empty, or no item is
    /// equipped in `slot`.
    pub fn update_item_text(&mut self, slot: &str, raw_text: &str) -> Result<(), BuildError> {
        self.recorded(|state| {
            let (trimmed_slot, trimmed_text) = state.entered_slot_and_text(slot, raw_text)?;
            let doc = state.active_build_mut()?;
            update_equipped_item_in_doc(doc, trimmed_slot, &trimmed_text)
        })
    }

    /// Clears `slot` in the active item set.
    ///
    /// # Errors
    ///
    /// Returns an error if no build is imported, `slot` is empty, or the slot does not exist.
    pub fn unequip_slot(&mut self, slot: &str) -> Result<(), BuildError> {
        self.recorded(|state| {
            let trimmed = slot.trim();
            if trimmed.is_empty() {
                return Err(BuildError::InvalidInput("item slot is empty".to_owned()));
            }
            let assignment = active_item_set_mut(state.active_build_mut()?)
                .and_then(|set| set.slots.iter_mut().find(|s| s.name == trimmed))
                .ok_or_else(|| not_found(format_args!("item slot {trimmed}")))?;
            assignment.item_id = 0;
            assignment.active = false;
            Ok(())
        })
    }

    /// Toggles whether the equipped flask in `slot` is active. Returns the new state.
    ///
    /// # Errors
    ///
    /// Returns an error if no build is imported, `slot` is empty or not a flask slot, or no item
    /// is equipped in `slot`.
    pub fn toggle_flask(&mut self, slot: &str) -> Result<bool, BuildError> {
        self.recorded(|state| {
            let doc = state.active_build_mut()?;
            let trimmed = slot.trim();
            if trimmed.is_empty() {
                return Err(BuildError::InvalidInput("item slot is empty".to_owned()));
            }
            if !is_toggleable_consumable_slot(doc.game, trimmed) {
                return Err(BuildError::InvalidInput(format!(
                    "slot '{trimmed}' is not a flask slot"
                )));
            }
            let item_id = active_item_set_mut(doc)
                .and_then(|set| set.slots.iter().find(|s| s.name == trimmed))
                .map(|s| s.item_id)
                .filter(|&id| id != 0)
                .ok_or_else(|| not_found(format_args!("equipped flask in slot {trimmed}")))?;
            if !doc.items.iter().any(|item| item.id == item_id) {
                return Err(not_found(format_args!("item {item_id}")));
            }
            let assignment = active_item_set_mut(doc)
                .and_then(|set| set.slots.iter_mut().find(|s| s.name == trimmed))
                .ok_or_else(|| not_found(format_args!("equipped flask in slot {trimmed}")))?;
            assignment.active = !assignment.active;
            Ok(assignment.active)
        })
    }
}
