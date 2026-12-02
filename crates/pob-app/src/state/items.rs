//! Item slot and flask edits of the active build.

use pob_core::Game;
use pob_core::build_xml::{BuildDocument, ItemSet, RawItem, SlotAssignment};

use super::AppState;
use super::edit::not_found;
use crate::AppError;

/// The active item set, creating an empty one if the build has none.
fn ensure_active_item_set_mut(doc: &mut BuildDocument) -> &mut ItemSet {
    if doc.item_sets.is_empty() {
        doc.item_sets.push(ItemSet {
            id: doc.active_item_set,
            title: None,
            use_second_weapon_set: false,
            slots: Vec::new(),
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
fn active_item_set_mut(doc: &mut BuildDocument) -> Option<&mut ItemSet> {
    let index = doc
        .item_sets
        .iter()
        .position(|set| set.id == doc.active_item_set)
        .unwrap_or(0);
    doc.item_sets.get_mut(index)
}

fn is_toggleable_consumable_slot(game: Game, slot: &str) -> bool {
    match game {
        Game::Poe1 => matches!(
            slot,
            "Flask 1" | "Flask 2" | "Flask 3" | "Flask 4" | "Flask 5"
        ),
        Game::Poe2 => matches!(
            slot,
            "Flask 1" | "Flask 2" | "Charm 1" | "Charm 2" | "Charm 3"
        ),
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

fn validate_slot_and_text<'a>(
    slot: &'a str,
    raw_text: &'a str,
) -> Result<(&'a str, &'a str), AppError> {
    let trimmed_slot = slot.trim();
    let trimmed_text = raw_text.trim();
    if trimmed_slot.is_empty() {
        return Err(AppError::InvalidInput("item slot is empty".to_owned()));
    }
    if trimmed_text.is_empty() {
        return Err(AppError::InvalidInput("item text is empty".to_owned()));
    }
    Ok((trimmed_slot, trimmed_text))
}

impl AppState {
    /// Adds a custom item from raw text and equips it into `slot` in the active item set.
    ///
    /// # Errors
    ///
    /// Returns an error if no build is imported or `slot` or `raw_text` is empty.
    pub fn equip_custom_item(&mut self, slot: &str, raw_text: &str) -> Result<(), AppError> {
        self.recorded(|state| {
            let (trimmed_slot, trimmed_text) = validate_slot_and_text(slot, raw_text)?;
            let doc = state.active_build_mut()?;
            let next_id = doc
                .items
                .iter()
                .map(|item| item.id)
                .max()
                .unwrap_or(0)
                .saturating_add(1);
            doc.items.push(RawItem {
                id: next_id,
                variant: None,
                variant_alt: None,
                variant_alt2: None,
                variant_alt3: None,
                variant_alt4: None,
                variant_alt5: None,
                text: trimmed_text.to_owned(),
                mod_ranges: Vec::new(),
            });
            let set = ensure_active_item_set_mut(doc);
            if let Some(existing) = set.slots.iter_mut().find(|s| s.name == trimmed_slot) {
                existing.item_id = next_id;
                existing.active = true;
            } else {
                set.slots.push(SlotAssignment {
                    name: trimmed_slot.to_owned(),
                    item_id: next_id,
                    active: true,
                });
            }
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
    pub fn update_item_text(&mut self, slot: &str, raw_text: &str) -> Result<(), AppError> {
        self.recorded(|state| {
            let (trimmed_slot, trimmed_text) = validate_slot_and_text(slot, raw_text)?;
            let doc = state.active_build_mut()?;
            let item_id = active_item_set_mut(doc)
                .and_then(|set| set.slots.iter().find(|s| s.name == trimmed_slot))
                .map(|s| s.item_id)
                .filter(|&id| id != 0)
                .ok_or_else(|| not_found(format_args!("equipped item in slot {trimmed_slot}")))?;
            let item = doc
                .items
                .iter_mut()
                .find(|item| item.id == item_id)
                .ok_or_else(|| not_found(format_args!("item {item_id}")))?;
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
            Ok(())
        })
    }

    /// Clears `slot` in the active item set.
    ///
    /// # Errors
    ///
    /// Returns an error if no build is imported, `slot` is empty, or the slot does not exist.
    pub fn unequip_slot(&mut self, slot: &str) -> Result<(), AppError> {
        self.recorded(|state| {
            let trimmed = slot.trim();
            if trimmed.is_empty() {
                return Err(AppError::InvalidInput("item slot is empty".to_owned()));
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
    pub fn toggle_flask(&mut self, slot: &str) -> Result<bool, AppError> {
        self.recorded(|state| {
            let doc = state.active_build_mut()?;
            let trimmed = slot.trim();
            if trimmed.is_empty() {
                return Err(AppError::InvalidInput("item slot is empty".to_owned()));
            }
            if !is_toggleable_consumable_slot(doc.game, trimmed) {
                return Err(AppError::InvalidInput(format!(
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
