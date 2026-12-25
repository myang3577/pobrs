//! Which slots take an item of the item databases.

use pob_core::Game;
use pob_data_gen::game_data::SHIELD_TYPES;

use super::CatalogItem;

/// Item types that the off hand takes, besides shields and one handed weapons. `PoE` 2 sceptres
/// have no weapon type.
const OFF_HAND_TYPES: &[&str] = &["Quiver", "Focus", "Sceptre"];
const WICKERMAN_SLOTS: &[&str] = &["Arm", "Body", "Head", "Leg"];
const PREFIX_SLOT_TYPES: &[(&str, &str)] = &[
    ("Ring ", "Ring"),
    ("Graft ", "Graft"),
    ("Charm ", "Charm"),
    ("Prospero's Coin ", "Prospero's Coin"),
];

fn matches_weapon_slot(game: Game, slot: &str, item: &CatalogItem) -> bool {
    // The primary slot comes from the same rule as the main hand: a weapon type or a hand tag.
    if slot == "Weapon 1" {
        return item.default_slot.as_deref() == Some("Weapon 1");
    }
    let item_type = item.item_type.as_str();
    OFF_HAND_TYPES.contains(&item_type)
        || SHIELD_TYPES.contains(&item_type)
        || (item.weapon_type.as_ref().is_some_and(|kind| kind.one_hand)
            && !(game == Game::Poe2 && item_type == "Spear"))
}

fn matches_flask_slot(game: Game, slot: &str, item: &CatalogItem) -> bool {
    match (game, slot) {
        (Game::Poe2, "Flask 1") => {
            item.item_type == "Flask"
                && item.sub_type.as_deref().map_or_else(
                    || item.base_name.ends_with("Life Flask"),
                    |sub_type| sub_type == "Life",
                )
        }
        (Game::Poe2, "Flask 2") => {
            item.item_type == "Flask"
                && item.sub_type.as_deref().map_or_else(
                    || item.base_name.ends_with("Mana Flask"),
                    |sub_type| sub_type == "Mana",
                )
        }
        _ => matches!(item.item_type.as_str(), "Flask" | "Tincture"),
    }
}

/// Whether a database item fits a slot filter or an equipment slot (or `Jewel`). An empty slot
/// fits every item.
#[must_use]
pub fn catalog_item_matches_slot(game: Game, slot: &str, item: &CatalogItem) -> bool {
    if slot.is_empty() {
        return true;
    }
    if slot == "Jewel" {
        return item.item_type == "Jewel";
    }
    let normalized = slot
        .strip_suffix(" Swap")
        .or_else(|| slot.strip_suffix(" Set 3"))
        .unwrap_or(slot);
    if matches!(normalized, "Weapon 1" | "Weapon 2") {
        return matches_weapon_slot(game, normalized, item);
    }
    if normalized == "Flask" || normalized.starts_with("Flask ") {
        return matches_flask_slot(game, normalized, item);
    }
    if WICKERMAN_SLOTS.contains(&normalized) {
        return item.item_type == "Viscera" && item.default_slot.as_deref() == Some(normalized);
    }
    PREFIX_SLOT_TYPES
        .iter()
        .find(|(prefix, _)| normalized.starts_with(prefix))
        .map_or(item.item_type == normalized, |(_, item_type)| {
            item.item_type == *item_type
        })
}
