//! Which slots take an item of the item databases.

use pob_core::Game;
use pob_data_gen::game_data::SHIELD_TYPES;

use super::CatalogItem;
use crate::BuildView;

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

/// What decides the slots of a database item, besides the item.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SlotRules {
    /// The game of the build.
    pub game: Game,
    /// Whether both `PoE` 2 flask slots take Life and Mana Flasks.
    pub any_flask_slot: bool,
}

impl SlotRules {
    /// The rules of `build`, or of a new build of `game`.
    #[must_use]
    pub fn of(game: Game, build: Option<&BuildView>) -> Self {
        Self {
            game,
            any_flask_slot: build.is_some_and(|build| build.any_flask_slot),
        }
    }
}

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

fn matches_flask_slot(rules: SlotRules, slot: &str, item: &CatalogItem) -> bool {
    let is_kind = |kind: &str| {
        item.sub_type.as_deref().map_or_else(
            || item.base_name.ends_with(&format!("{kind} Flask")),
            |sub_type| sub_type == kind,
        )
    };
    match (rules.game, slot) {
        (Game::Poe2, "Flask 1" | "Flask 2") => {
            let life = slot == "Flask 1";
            item.item_type == "Flask"
                && ((life || rules.any_flask_slot) && is_kind("Life")
                    || (!life || rules.any_flask_slot) && is_kind("Mana"))
        }
        _ => matches!(item.item_type.as_str(), "Flask" | "Tincture"),
    }
}

/// Whether a database item fits a slot filter or an equipment slot (or `Jewel`). An empty slot
/// fits every item.
#[must_use]
pub fn catalog_item_matches_slot(rules: SlotRules, slot: &str, item: &CatalogItem) -> bool {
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
        return matches_weapon_slot(rules.game, normalized, item);
    }
    if normalized == "Flask" || normalized.starts_with("Flask ") {
        return matches_flask_slot(rules, normalized, item);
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
