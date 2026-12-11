//! Non-mutating item equip preview and unequipped item/jewel pool CRUD.

use pob_core::Game;
use pob_core::build_xml::{BuildDocument, RawItem};
use pob_data_gen::game_data::{BaseItemDef, GameDataBundle, UniqueItemDef};

use super::controls::find_item_ref;
use super::craft::identity::{
    item_class_from_text, raw_base_name, resolve_base, resolve_item_type,
};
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
        Game::Poe1 => matches!(
            slot,
            "Graft 1" | "Graft 2" | "Head" | "Body" | "Arm" | "Leg"
        ),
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

const POE1_EQUIP_SLOTS: [&str; 24] = [
    "Weapon 1",
    "Weapon 2",
    "Weapon 1 Swap",
    "Weapon 2 Swap",
    "Helmet",
    "Body Armour",
    "Gloves",
    "Boots",
    "Amulet",
    "Ring 1",
    "Ring 2",
    "Ring 3",
    "Belt",
    "Flask 1",
    "Flask 2",
    "Flask 3",
    "Flask 4",
    "Flask 5",
    "Graft 1",
    "Graft 2",
    "Head",
    "Body",
    "Arm",
    "Leg",
];

const POE2_EQUIP_SLOTS: [&str; 22] = [
    "Weapon 1",
    "Weapon 2",
    "Weapon 1 Swap",
    "Weapon 2 Swap",
    "Helmet",
    "Body Armour",
    "Gloves",
    "Boots",
    "Amulet",
    "Ring 1",
    "Ring 2",
    "Ring 3",
    "Belt",
    "Charm 1",
    "Charm 2",
    "Charm 3",
    "Flask 1",
    "Flask 2",
    "Arm 1",
    "Arm 2",
    "Leg 1",
    "Leg 2",
];

fn slot_accepts_poe2_flask(slot: &str, base_name: &str, strict: bool) -> bool {
    let expected = if slot == "Flask 1" {
        "Life Flask"
    } else {
        "Mana Flask"
    };
    if base_name.ends_with(expected) {
        return true;
    }
    if strict {
        return false;
    }
    let lower = base_name.to_ascii_lowercase();
    if lower.contains("life") {
        slot == "Flask 1"
    } else if lower.contains("mana") {
        slot == "Flask 2"
    } else {
        true
    }
}

fn slot_accepts_type(
    game: Game,
    slot: &str,
    item_type: &str,
    base_name: &str,
    base: Option<&BaseItemDef>,
    strict_poe2_flask: bool,
) -> bool {
    if socket_parent(game, slot).is_some() {
        return item_type == "Jewel" && (game == Game::Poe2 || base_name.ends_with("Eye Jewel"));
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
        "Graft 1" | "Graft 2" => game == Game::Poe1 && item_type == "Graft",
        "Arm 1" | "Arm 2" => limb_matches(item_type, base, base_name, "Arm"),
        "Leg 1" | "Leg 2" => limb_matches(item_type, base, base_name, "Leg"),
        "Head" | "Body" | "Arm" | "Leg" if item_type == "Viscera" => {
            let tag = format!("viscera_{}", slot.to_ascii_lowercase());
            base.is_some_and(|base| base.tags.contains(&tag))
        }
        "Flask 1" | "Flask 2" if game == Game::Poe2 => {
            item_type == "Flask" && slot_accepts_poe2_flask(slot, base_name, strict_poe2_flask)
        }
        slot if slot.starts_with("Flask ") => matches!(item_type, "Flask" | "Tincture"),
        slot if slot.starts_with("Charm ") => game == Game::Poe2 && item_type == "Charm",
        slot => item_type == slot,
    }
}

fn limb_matches(item_type: &str, base: Option<&BaseItemDef>, name: &str, part: &str) -> bool {
    item_type == "Transcendent Limb"
        && base.map_or_else(
            || name.ends_with(part),
            |base| {
                base.sub_type
                    .as_deref()
                    .is_some_and(|kind| kind.ends_with(part))
            },
        )
}

pub(super) fn slot_accepts_unique(
    game: Game,
    slot: &str,
    item: &UniqueItemDef,
    data: &GameDataBundle,
) -> bool {
    if socket_parent(game, slot).is_some() && game == Game::Poe2 {
        return false;
    }
    let base = resolve_base(&item.base_name, data);
    slot_accepts_type(game, slot, &item.item_type, &item.base_name, base, true)
}

/// Returns the valid equipment slots for `raw` in `game`, ordered like the UI slot list.
///
/// Jewels return an empty list because they socket into passive tree sockets instead of gear slots.
/// When an item's type cannot be inferred, all standard slots for `game` are returned.
#[must_use]
pub fn compatible_item_slots(
    game: Game,
    raw: &RawItem,
    data: Option<&GameDataBundle>,
) -> Vec<String> {
    let slots: &[&str] = match game {
        Game::Poe1 => &POE1_EQUIP_SLOTS,
        Game::Poe2 => &POE2_EQUIP_SLOTS,
    };
    let base_name = raw_base_name(&raw.text);
    let item_class = item_class_from_text(&raw.text);
    let Some(item_type) = resolve_item_type(game, &base_name, item_class, &raw.text, data) else {
        return slots.iter().map(|&slot| slot.to_owned()).collect();
    };
    let base = data.and_then(|bundle| resolve_base(&base_name, bundle));
    let resolved_base = base.map_or(base_name.as_str(), |base| base.name.as_str());
    slots
        .iter()
        .copied()
        .filter(|&slot| slot_accepts_type(game, slot, &item_type, resolved_base, base, false))
        .map(str::to_owned)
        .collect()
}

fn validate_pool_item_slot(
    game: Game,
    slot: &str,
    raw: &RawItem,
    data: Option<&GameDataBundle>,
) -> Result<(), AppError> {
    let base_name = raw_base_name(&raw.text);
    let item_class = item_class_from_text(&raw.text);
    let Some(item_type) = resolve_item_type(game, &base_name, item_class, &raw.text, data) else {
        return Ok(());
    };
    let base = data.and_then(|bundle| resolve_base(&base_name, bundle));
    let resolved_base = base.map_or(base_name.as_str(), |base| base.name.as_str());
    if !slot_accepts_type(game, slot, &item_type, resolved_base, base, false) {
        return Err(AppError::InvalidInput(format!(
            "cannot equip {item_type} into slot '{slot}'"
        )));
    }
    Ok(())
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
    /// Returns an error if there is no active build, the item is missing, the slot is invalid, or
    /// the item cannot be equipped in `slot`.
    pub fn equip_pool_item(&mut self, item_id: u32, slot: &str) -> Result<(), AppError> {
        self.recorded(|state| {
            let doc = state.active_build_ref()?;
            let game = doc.game;
            let slot = checked_slot(game, slot)?.to_owned();
            let item = find_item_ref(doc, item_id)?;
            let data = state.bundle(game).map(|bundle| &bundle.data);
            validate_pool_item_slot(game, &slot, item, data)?;
            let doc = state.active_build_mut()?;
            assign_item_slot(doc, &slot, item_id);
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
        let item = find_item_ref(self.active_build_ref()?, item_id)?.clone();
        self.add_item_copy(&item)
    }

    /// Adds a copy of an item, for example of a shared item, to the item pool. Returns its ID.
    ///
    /// # Errors
    ///
    /// Returns an error if no build is imported or the build has no free item ID.
    pub fn add_item_copy(&mut self, item: &RawItem) -> Result<u32, AppError> {
        self.recorded(|state| {
            let doc = state.active_build_mut()?;
            let mut copy = item.clone();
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
