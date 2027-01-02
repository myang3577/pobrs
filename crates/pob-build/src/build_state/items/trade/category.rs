//! The trade category of a slot and its item (`TradeHelpers.getTradeCategory` and the jewel
//! types of `TradeQueryGenerator:StartQuery`).

use pob_core::Game;

use crate::BuildState;
use crate::build_state::items::craft::identity::{raw_base_name, resolve_base};

/// The kind of jewel that a jewel search looks for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TradeJewelType {
    /// A jewel without a special base.
    #[default]
    Base,
    /// An abyss jewel (`PoE` 1).
    Abyss,
    /// A radius jewel, such as a Time-Lost jewel (`PoE` 2).
    Radius,
}

/// The trade category of an item, for a search of similar items.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TradeItemCategory {
    /// The `category` option of the trade site, such as `armour.helmet`.
    pub query: &'static str,
    /// The item type of the base, such as `Helmet`.
    pub label: String,
    /// The name of the base, such as `Iron Hat`. The name of a magic item holds its affixes,
    /// so only the resolved base gives it.
    pub base: String,
}

/// The slot of an item of `item_type` when the item is in none.
fn default_slot(item_type: &str) -> &'static str {
    match item_type {
        "Helmet" => "Helmet",
        "Body Armour" => "Body Armour",
        "Gloves" => "Gloves",
        "Boots" => "Boots",
        "Amulet" => "Amulet",
        "Ring" => "Ring 1",
        "Belt" => "Belt",
        "Jewel" => "Jewel",
        "Flask" => "Flask 1",
        _ => "Weapon 1",
    }
}

impl BuildState {
    /// The trade category of the item `raw_text` in `slot`, or in the slot of its base, for the
    /// game of the active build. `None` for an unknown base or an item without a category.
    #[must_use]
    pub fn trade_item_category(
        &self,
        raw_text: &str,
        slot: Option<&str>,
    ) -> Option<TradeItemCategory> {
        let game = self.active_build_ref().ok()?.game;
        let data = &self.game_data(game)?.data;
        let base = resolve_base(&raw_base_name(raw_text), data)?;
        let slot = slot.unwrap_or_else(|| default_slot(&base.item_type));
        let abyss = base.tags.iter().any(|tag| tag == "abyss_jewel");
        let jewel_type = if abyss {
            TradeJewelType::Abyss
        } else {
            TradeJewelType::Base
        };
        let (query, _) = slot_category(game, Some(slot), Some(&base.item_type), jewel_type)?;
        Some(TradeItemCategory {
            query,
            label: base.item_type.clone(),
            base: base.name.clone(),
        })
    }
}

/// The category of a search: the item category filter of the trade site and the category of the
/// value ranges of the query mods.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct TradeCategory {
    /// The `category` option of the trade site, such as `armour.helmet`.
    pub(super) query: &'static str,
    /// The category of the value ranges, such as `Helmet`.
    pub(super) ranges: &'static str,
}

/// The `category` option of the trade site and the category of the value ranges.
type Category = (&'static str, &'static str);

/// The category of a weapon slot of `PoE` 1 with an item of `item_type`.
fn poe1_weapon(item_type: &str) -> Category {
    match item_type {
        "Shield" => ("armour.shield", "Shield"),
        "Quiver" => ("armour.quiver", "Quiver"),
        "Bow" => ("weapon.bow", "Bow"),
        "Staff" => ("weapon.staff", "Staff"),
        "Two Handed Sword" => ("weapon.twosword", "2HSword"),
        "Two Handed Axe" => ("weapon.twoaxe", "2HAxe"),
        "Two Handed Mace" => ("weapon.twomace", "2HMace"),
        "Fishing Rod" => ("weapon.rod", "FishingRod"),
        "One Handed Sword" => ("weapon.onesword", "1HSword"),
        "One Handed Axe" => ("weapon.oneaxe", "1HAxe"),
        "One Handed Mace" => ("weapon.onemace", "1HMace"),
        "Sceptre" => ("weapon.sceptre", "Sceptre"),
        "Wand" => ("weapon.wand", "Wand"),
        "Dagger" => ("weapon.dagger", "Dagger"),
        "Claw" => ("weapon.claw", "Claw"),
        kind if kind.contains("Two Handed") => ("weapon.twomelee", "2HWeapon"),
        kind if kind.contains("One Handed") => ("weapon.one", "1HWeapon"),
        _ => ("weapon", "1HWeapon"),
    }
}

/// The category of a weapon slot of `PoE` 2 with an item of `item_type`.
fn poe2_weapon(item_type: &str) -> Option<Category> {
    match item_type {
        "Targe" => Some(("armour.targe", "Targe")),
        "Tower Shield" => Some(("armour.towershield", "TowerShield")),
        "Crest Shield" => Some(("armour.crestshield", "CrestShield")),
        "Focus" => Some(("armour.focus", "Focus")),
        "Buckler" => Some(("armour.buckler", "Buckler")),
        "Quiver" => Some(("armour.quiver", "Quiver")),
        "Bow" => Some(("weapon.bow", "Bow")),
        "Crossbow" => Some(("weapon.crossbow", "Crossbow")),
        "Trap" => Some(("weapon.trap", "Trap")),
        "Talisman" => Some(("weapon.talisman", "Talisman")),
        "Quarterstaff" => Some(("weapon.warstaff", "Quarterstaff")),
        "Staff" => Some(("weapon.staff", "Staff")),
        "Two Hand Sword" => Some(("weapon.twosword", "2HSword")),
        "Two Hand Axe" => Some(("weapon.twoaxe", "2HAxe")),
        "Two Hand Mace" => Some(("weapon.twomace", "2HMace")),
        "One Hand Sword" => Some(("weapon.onesword", "1HSword")),
        "Spear" => Some(("weapon.spear", "Spear")),
        "Flail" => Some(("weapon.flail", "Flail")),
        "One Hand Axe" => Some(("weapon.oneaxe", "1HAxe")),
        "One Hand Mace" => Some(("weapon.onemace", "1HMace")),
        "Sceptre" => Some(("weapon.sceptre", "Sceptre")),
        "Wand" => Some(("weapon.wand", "Wand")),
        "Dagger" => Some(("weapon.dagger", "Dagger")),
        "Claw" => Some(("weapon.claw", "Claw")),
        kind if kind.contains("Two Hand") => Some(("weapon.twomelee", "2HWeapon")),
        kind if kind.contains("One Hand") => Some(("weapon.one", "1HWeapon")),
        _ => None,
    }
}

/// The category of a jewel search of `jewel_type`. A tree socket and a jewel slot of an item
/// take jewels.
fn jewel(game: Game, jewel_type: TradeJewelType) -> Option<Category> {
    match (game, jewel_type) {
        (Game::Poe1, TradeJewelType::Base) => Some(("jewel.base", "BaseJewel")),
        (Game::Poe1, TradeJewelType::Abyss) => Some(("jewel.abyss", "AbyssJewel")),
        (Game::Poe2, TradeJewelType::Base) => Some(("jewel", "BaseJewel")),
        (Game::Poe2, TradeJewelType::Radius) => Some(("jewel", "RadiusJewel")),
        _ => None,
    }
}

/// Whether the trade search supports the slot `slot` of `game`.
#[must_use]
pub fn trade_slot_supported(game: Game, slot: &str) -> bool {
    slot_category(game, Some(slot), None, TradeJewelType::Base).is_some()
}

/// The category of a search for the slot `slot` (`None` for a tree socket) that holds an item
/// of `item_type`, or `None` if the trade search does not support the slot.
pub(super) fn trade_category(
    game: Game,
    slot: Option<&str>,
    item_type: Option<&str>,
    jewel_type: TradeJewelType,
) -> Option<TradeCategory> {
    slot_category(game, slot, item_type, jewel_type)
        .map(|(query, ranges)| TradeCategory { query, ranges })
}

fn slot_category(
    game: Game,
    slot: Option<&str>,
    item_type: Option<&str>,
    jewel_type: TradeJewelType,
) -> Option<Category> {
    let Some(slot) = slot else {
        return jewel(game, jewel_type);
    };
    // Abyssal sockets of PoE 1 items take abyss jewels.
    if game == Game::Poe1 && slot.contains("Abyssal") {
        return jewel(game, TradeJewelType::Abyss);
    }
    if slot.contains("Jewel") {
        return jewel(game, jewel_type);
    }
    if slot.starts_with("Weapon ") {
        return match (game, item_type) {
            (_, None) => Some(("weapon.one", "1HWeapon")),
            (Game::Poe1, Some(item_type)) => Some(poe1_weapon(item_type)),
            (Game::Poe2, Some(item_type)) => poe2_weapon(item_type),
        };
    }
    match (game, slot) {
        (_, "Body Armour") => Some(("armour.chest", "Chest")),
        (_, "Helmet") => Some(("armour.helmet", "Helmet")),
        (_, "Gloves") => Some(("armour.gloves", "Gloves")),
        (_, "Boots") => Some(("armour.boots", "Boots")),
        (_, "Amulet") => Some(("accessory.amulet", "Amulet")),
        (_, "Ring 1" | "Ring 2" | "Ring 3") => Some(("accessory.ring", "Ring")),
        (_, "Belt") => Some(("accessory.belt", "Belt")),
        (Game::Poe1, slot) if slot.starts_with("Flask") => Some(("flask", "Flask")),
        (Game::Poe2, "Flask 1") => Some(("flask.life", "LifeFlask")),
        (Game::Poe2, "Flask 2") => Some(("flask.mana", "ManaFlask")),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_slots_and_items_to_trade_categories() {
        let of = |game, slot, item, jewel_type| {
            trade_category(game, slot, item, jewel_type).map(|found| (found.query, found.ranges))
        };
        let base = TradeJewelType::Base;
        assert_eq!(
            of(Game::Poe1, Some("Helmet"), None, base),
            Some(("armour.helmet", "Helmet"))
        );
        assert_eq!(
            of(Game::Poe1, Some("Weapon 2"), Some("Shield"), base),
            Some(("armour.shield", "Shield"))
        );
        assert_eq!(
            of(
                Game::Poe1,
                Some("Weapon 1"),
                Some("Thrusting One Handed Sword"),
                base
            ),
            Some(("weapon.one", "1HWeapon"))
        );
        assert_eq!(
            of(Game::Poe1, Some("Weapon 1"), None, base),
            Some(("weapon.one", "1HWeapon"))
        );
        assert_eq!(
            of(Game::Poe1, None, None, TradeJewelType::Abyss),
            Some(("jewel.abyss", "AbyssJewel"))
        );
        assert_eq!(
            of(Game::Poe1, Some("Weapon 1 Abyssal Socket 1"), None, base),
            Some(("jewel.abyss", "AbyssJewel"))
        );
        assert_eq!(
            of(Game::Poe1, Some("Flask 3"), None, base),
            Some(("flask", "Flask"))
        );
        assert_eq!(
            of(Game::Poe2, Some("Weapon 1"), Some("Quarterstaff"), base),
            Some(("weapon.warstaff", "Quarterstaff"))
        );
        assert_eq!(
            of(Game::Poe2, Some("Weapon 1 Jewel Socket 1"), None, base),
            Some(("jewel", "BaseJewel"))
        );
        assert_eq!(
            of(
                Game::Poe2,
                Some("Weapon 1 Jewel Socket 1"),
                Some("Jewel"),
                base
            ),
            Some(("jewel", "BaseJewel"))
        );
        assert_eq!(
            of(Game::Poe2, None, None, TradeJewelType::Radius),
            Some(("jewel", "RadiusJewel"))
        );
        for (shield, found) in [
            ("Targe", ("armour.targe", "Targe")),
            ("Tower Shield", ("armour.towershield", "TowerShield")),
            ("Crest Shield", ("armour.crestshield", "CrestShield")),
            ("Buckler", ("armour.buckler", "Buckler")),
        ] {
            assert_eq!(
                of(Game::Poe2, Some("Weapon 2"), Some(shield), base),
                Some(found)
            );
        }
        assert_eq!(of(Game::Poe2, Some("Charm 1"), None, base), None);
        assert_eq!(of(Game::Poe2, None, None, TradeJewelType::Abyss), None);
        assert_eq!(
            of(Game::Poe2, Some("Flask 2"), None, base),
            Some(("flask.mana", "ManaFlask"))
        );
    }
}
