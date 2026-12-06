//! Non-mutating item equip preview and unequipped item/jewel pool CRUD.

use pob_core::Game;
use pob_core::build_xml::BuildDocument;
use pob_data_gen::game_data::UniqueItemDef;

use super::controls::find_item_ref;
use super::{
    apply_item_text_update, assign_item_slot, equip_item_in_doc, is_toggleable_consumable_slot,
    new_raw_item, next_item_id, update_equipped_item_in_doc, validate_item_text,
    validate_slot_and_text,
};
use crate::evaluate::diff_stat_deltas;
use crate::state::AppState;
use crate::state::edit::not_found;
use crate::state::jewels::is_jewel_text;
use crate::{AppError, ItemDiffPreview, evaluate_build};

fn socket_parent(game: Game, slot: &str) -> Option<&str> {
    let marker = match game {
        Game::Poe1 => " Abyssal Socket ",
        Game::Poe2 => " Jewel Socket ",
    };
    let (parent, index) = slot.split_once(marker)?;
    index.parse::<u32>().ok().filter(|&index| index > 0)?;
    Some(parent)
}

fn gear_slot(game: Game, slot: &str) -> bool {
    matches!(
        slot,
        "Weapon 1"
            | "Weapon 2"
            | "Weapon 1 Swap"
            | "Weapon 2 Swap"
            | "Helmet"
            | "Body Armour"
            | "Gloves"
            | "Boots"
            | "Belt"
            | "Amulet"
            | "Ring 1"
            | "Ring 2"
            | "Ring 3"
    ) || match game {
        Game::Poe1 => matches!(slot, "Graft 1" | "Graft 2"),
        Game::Poe2 => matches!(slot, "Arm 1" | "Arm 2" | "Leg 1" | "Leg 2"),
    }
}

pub(super) fn checked_slot(game: Game, slot: &str) -> Result<&str, AppError> {
    let slot = slot.trim();
    if gear_slot(game, slot)
        || is_toggleable_consumable_slot(game, slot)
        || socket_parent(game, slot).is_some_and(|parent| gear_slot(game, parent))
    {
        return Ok(slot);
    }
    Err(AppError::InvalidInput(format!(
        "invalid {game:?} item slot '{slot}'"
    )))
}

pub(super) fn slot_accepts_unique(game: Game, slot: &str, item: &UniqueItemDef) -> bool {
    let item_type = item.item_type.as_str();
    if socket_parent(game, slot).is_some() {
        return game == Game::Poe1 && item_type == "Jewel" && item.base_name.ends_with("Eye Jewel");
    }
    match slot.trim_end_matches(" Swap") {
        "Weapon 1" => weapon_type(item_type) && !(game == Game::Poe2 && item_type == "Sceptre"),
        "Weapon 2" => {
            matches!(item_type, "Shield" | "Quiver" | "Focus")
                || (weapon_type(item_type)
                    && !two_handed(item_type)
                    && !(game == Game::Poe2 && item_type == "Spear"))
        }
        "Ring 1" | "Ring 2" | "Ring 3" => item_type == "Ring",
        "Graft 1" | "Graft 2" => item_type == "Graft",
        "Arm 1" | "Arm 2" | "Leg 1" | "Leg 2" if game == Game::Poe2 => {
            item_type == "Transcendent Limb"
        }
        "Flask 1" | "Flask 2" if game == Game::Poe2 => {
            item_type == "Flask"
                && item.base_name.ends_with(if slot == "Flask 1" {
                    "Life Flask"
                } else {
                    "Mana Flask"
                })
        }
        slot if slot.starts_with("Flask ") => matches!(item_type, "Flask" | "Tincture"),
        slot if slot.starts_with("Charm ") => item_type == "Charm",
        slot => item_type == slot,
    }
}

fn weapon_type(item_type: &str) -> bool {
    two_handed(item_type)
        || item_type.starts_with("One Hand")
        || matches!(
            item_type,
            "Claw" | "Dagger" | "Rune Dagger" | "Flail" | "Sceptre" | "Spear" | "Wand" | "TrapTool"
        )
}

fn two_handed(item_type: &str) -> bool {
    item_type.starts_with("Two Hand")
        || matches!(
            item_type,
            "Bow" | "Crossbow" | "Staff" | "Warstaff" | "Fishing Rod" | "Talisman"
        )
}

impl AppState {
    fn preview_item_change(
        &self,
        slot: &str,
        raw_text: &str,
        apply: impl FnOnce(&mut BuildDocument, &str, &str) -> Result<(), AppError>,
    ) -> Result<ItemDiffPreview, AppError> {
        let (trimmed_slot, trimmed_text) = validate_slot_and_text(slot, raw_text)?;
        let doc = self.active_build_ref()?;
        let bundle = self
            .bundle(doc.game)
            .ok_or(AppError::BundleNotLoaded(doc.game))?;
        let before = evaluate_build(doc, bundle)?;
        let mut preview_doc = doc.clone();
        apply(&mut preview_doc, trimmed_slot, trimmed_text)?;
        let after = evaluate_build(&preview_doc, bundle)?;
        Ok(ItemDiffPreview {
            slot: trimmed_slot.to_owned(),
            deltas: diff_stat_deltas(&before, &after),
        })
    }

    /// Computes non-mutating headline stat deltas for equipping `raw_text` into `slot`.
    ///
    /// Does not modify the active build document or record an undo step.
    ///
    /// # Errors
    ///
    /// Returns an error if no build is imported, game data for the build's game is not loaded,
    /// `slot` or `raw_text` is empty, or build evaluation fails.
    pub fn preview_equip_item(
        &self,
        slot: &str,
        raw_text: &str,
    ) -> Result<ItemDiffPreview, AppError> {
        self.preview_item_change(slot, raw_text, |doc, trimmed_slot, trimmed_text| {
            equip_item_in_doc(doc, trimmed_slot, trimmed_text);
            Ok(())
        })
    }

    /// Computes non-mutating stat deltas for updating the equipped item in `slot` in place.
    ///
    /// Matches [`Self::update_item_text`]: keeps `mod_ranges`, `variant*`, and `slot.active`.
    ///
    /// # Errors
    ///
    /// Returns an error if no build is imported, game data is not loaded, `slot` or `raw_text`
    /// is empty, no item is equipped in `slot`, or evaluation fails.
    pub fn preview_update_item_text(
        &self,
        slot: &str,
        raw_text: &str,
    ) -> Result<ItemDiffPreview, AppError> {
        self.preview_item_change(slot, raw_text, update_equipped_item_in_doc)
    }

    /// Adds an unequipped item (for example a tree jewel or stash item) to the build's item pool.
    ///
    /// Returns the assigned item ID.
    ///
    /// # Errors
    ///
    /// Returns an error if no build is imported or `raw_text` is empty.
    pub fn add_item(&mut self, raw_text: &str) -> Result<u32, AppError> {
        self.recorded(|state| {
            let trimmed_text = validate_item_text(raw_text)?;
            let doc = state.active_build_mut()?;
            let next_id = next_item_id(doc);
            doc.items.push(new_raw_item(next_id, trimmed_text));
            Ok(next_id)
        })
    }

    /// Equips an existing pool item in the active item set by stable item ID.
    ///
    /// # Errors
    ///
    /// Returns an error if there is no active build, the item is missing, or the slot is invalid.
    pub fn equip_pool_item(&mut self, item_id: u32, slot: &str) -> Result<(), AppError> {
        self.recorded(|state| {
            let doc = state.active_build_mut()?;
            let slot = checked_slot(doc.game, slot)?;
            find_item_ref(doc, item_id)?;
            assign_item_slot(doc, slot, item_id);
            Ok(())
        })
    }

    /// Copies a build item, including its variant selections and legacy roll values.
    ///
    /// Returns the ID of the unequipped copy.
    ///
    /// # Errors
    ///
    /// Returns an error if there is no active build, the item is missing, or there are no IDs left.
    pub fn duplicate_pool_item(&mut self, item_id: u32) -> Result<u32, AppError> {
        self.recorded(|state| {
            let doc = state.active_build_mut()?;
            let mut copy = find_item_ref(doc, item_id)?.clone();
            let id = next_item_id(doc);
            if doc.items.iter().any(|item| item.id == id) {
                return Err(AppError::InvalidInput(
                    "no free item ID after the last item".to_owned(),
                ));
            }
            copy.id = id;
            doc.items.push(copy);
            Ok(id)
        })
    }

    /// Updates the raw text of any build item by `item_id` in place.
    ///
    /// Preserves the item's `id`, keeps `mod_ranges` when modifier line structure is unchanged, and
    /// clears `variant*` selections when variant lines change. If a socketed jewel is changed to
    /// non-jewel text, it is removed from tree jewel sockets.
    ///
    /// # Errors
    ///
    /// Returns an error if no build is imported, `raw_text` is empty, or no item has `item_id`.
    pub fn update_item_by_id(&mut self, item_id: u32, raw_text: &str) -> Result<(), AppError> {
        self.recorded(|state| {
            let trimmed_text = validate_item_text(raw_text)?;
            let doc = state.active_build_mut()?;
            let item = doc
                .items
                .iter_mut()
                .find(|item| item.id == item_id)
                .ok_or_else(|| not_found(format_args!("item {item_id}")))?;
            apply_item_text_update(item, trimmed_text);
            if !is_jewel_text(trimmed_text) {
                for spec in &mut doc.specs {
                    spec.sockets.retain(|_, socketed| *socketed != item_id);
                }
            }
            Ok(())
        })
    }

    /// Deletes an item from the build by `item_id`, clearing any slot or jewel socket references.
    ///
    /// # Errors
    ///
    /// Returns an error if no build is imported or no item has `item_id`.
    pub fn delete_item(&mut self, item_id: u32) -> Result<(), AppError> {
        self.recorded(|state| {
            let doc = state.active_build_mut()?;
            let index = doc
                .items
                .iter()
                .position(|item| item.id == item_id)
                .ok_or_else(|| not_found(format_args!("item {item_id}")))?;
            doc.items.remove(index);
            for set in &mut doc.item_sets {
                for slot in &mut set.slots {
                    if slot.item_id == item_id {
                        slot.item_id = 0;
                        slot.active = false;
                    }
                }
            }
            for spec in &mut doc.specs {
                spec.sockets.retain(|_, socketed| *socketed != item_id);
            }
            Ok(())
        })
    }
}
