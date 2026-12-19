//! Which slots take an item of the item databases.

use pob_core::Game;

use super::CatalogItem;

const TWO_HANDED_TYPES: &[&str] = &[
    "Bow",
    "Crossbow",
    "Fishing Rod",
    "Staff",
    "Talisman",
    "Trap",
    "Warstaff",
];
const ONE_HANDED_TYPES: &[&str] = &[
    "Claw",
    "Dagger",
    "Flail",
    "Rune Dagger",
    "Sceptre",
    "Spear",
    "Wand",
];
const WICKERMAN_SLOTS: &[&str] = &["Arm", "Body", "Head", "Leg"];
const PREFIX_SLOT_TYPES: &[(&str, &str)] = &[
    ("Ring ", "Ring"),
    ("Graft ", "Graft"),
    ("Charm ", "Charm"),
    ("Prospero's Coin ", "Prospero's Coin"),
];

fn is_two_handed(item_type: &str) -> bool {
    item_type.starts_with("Two Hand") || TWO_HANDED_TYPES.contains(&item_type)
}

fn is_weapon(item_type: &str) -> bool {
    is_two_handed(item_type)
        || item_type.starts_with("One Hand")
        || ONE_HANDED_TYPES.contains(&item_type)
}

fn matches_weapon_slot(game: Game, slot: &str, item_type: &str) -> bool {
    let poe2 = game == Game::Poe2;
    if slot == "Weapon 1" {
        return is_weapon(item_type) && !(poe2 && item_type == "Sceptre");
    }
    matches!(item_type, "Shield" | "Quiver" | "Focus")
        || (is_weapon(item_type) && !is_two_handed(item_type) && !(poe2 && item_type == "Spear"))
}

fn matches_flask_slot(game: Game, slot: &str, item: &CatalogItem) -> bool {
    match (game, slot) {
        (Game::Poe2, "Flask 1") => {
            item.item_type == "Flask" && item.base_name.ends_with("Life Flask")
        }
        (Game::Poe2, "Flask 2") => {
            item.item_type == "Flask" && item.base_name.ends_with("Mana Flask")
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
        return matches_weapon_slot(game, normalized, &item.item_type);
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
