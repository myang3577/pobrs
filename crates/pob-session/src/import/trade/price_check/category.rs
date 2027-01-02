//! The trade category of the item classes that the game writes.

use pob_core::Game;

use crate::views::items::clipboard::game_item::GameItem;

/// The start of the categories of the items for the members of a heist.
pub(super) const HEIST_EQUIPMENT: &str = "heistequipment.";

/// The trade category of `item`. `None` for a class that the trade site finds by the base type.
pub(super) fn category(game: Game, item: &GameItem) -> Option<&'static str> {
    if item.class == "Jewels" && item.base_type.ends_with("Cluster Jewel") {
        return Some("jewel.cluster");
    }
    if game == Game::Poe1 && item.class == "Viscera" {
        return Some(viscera_category(item));
    }
    let class = item.class.as_str();
    shared_category(class).or_else(|| match game {
        Game::Poe1 => poe1_category(class),
        Game::Poe2 => poe2_category(class),
    })
}

/// The trade category of a `PoE` 1 Viscera, from the body part below its name.
fn viscera_category(item: &GameItem) -> &'static str {
    let lines = item
        .text
        .lines()
        .map(str::trim)
        .skip_while(|line| *line != "--------")
        .skip(1)
        .take_while(|line| *line != "--------");
    for line in lines {
        match line {
            "Head" => return "viscera.head",
            "Torso" => return "viscera.body",
            "Upper Limb" => return "viscera.arm",
            "Lower Limb" => return "viscera.leg",
            _ => {}
        }
    }
    "viscera"
}

/// Whether the base of an item of `category` says more than its category.
pub(super) fn is_searched_by_base(category: &str) -> bool {
    category.starts_with(HEIST_EQUIPMENT)
        || matches!(
            category,
            "flask" | "flask.charm" | "tincture" | "jewel.cluster" | "azmeri.charm"
        )
}

/// Whether players craft the items of `category` from a base that they choose.
pub(super) fn is_crafted_from_base(category: &str) -> bool {
    category == "jewel.cluster"
        || !(is_searched_by_base(category)
            || matches!(category, "accessory.trinket" | "sanctum.relic"))
}

fn shared_category(class: &str) -> Option<&'static str> {
    Some(match class {
        "Amulets" => "accessory.amulet",
        "Belts" => "accessory.belt",
        "Rings" => "accessory.ring",
        "Body Armours" => "armour.chest",
        "Boots" => "armour.boots",
        "Gloves" => "armour.gloves",
        "Helmets" => "armour.helmet",
        "Quivers" => "armour.quiver",
        "Relics" => "sanctum.relic",
        "Shields" => "armour.shield",
        "Jewels" => "jewel",
        "Life Flasks" | "Mana Flasks" => "flask",
        "Bows" => "weapon.bow",
        "Claws" => "weapon.claw",
        "Daggers" => "weapon.dagger",
        "Fishing Rods" => "weapon.rod",
        "One Hand Axes" => "weapon.oneaxe",
        "One Hand Maces" => "weapon.onemace",
        "One Hand Swords" => "weapon.onesword",
        "Sceptres" => "weapon.sceptre",
        "Staves" => "weapon.staff",
        "Two Hand Axes" => "weapon.twoaxe",
        "Two Hand Maces" => "weapon.twomace",
        "Two Hand Swords" => "weapon.twosword",
        "Wands" => "weapon.wand",
        _ => return None,
    })
}

fn poe1_category(class: &str) -> Option<&'static str> {
    Some(match class {
        "Abyss Jewels" => "jewel.abyss",
        "Charms" => "azmeri.charm",
        "Contracts" => "heistmission.contract",
        "Heist Brooches" => "heistequipment.heistreward",
        "Heist Cloaks" => "heistequipment.heistutility",
        "Heist Gear" => "heistequipment.heistweapon",
        "Heist Tools" => "heistequipment.heisttool",
        "Hybrid Flasks" | "Utility Flasks" => "flask",
        "Rune Daggers" => "weapon.runedagger",
        "Thrusting One Hand Swords" => "weapon.onesword",
        "Tinctures" => "tincture",
        "Trinkets" => "accessory.trinket",
        "Warstaves" => "weapon.warstaff",
        _ => return None,
    })
}

fn poe2_category(class: &str) -> Option<&'static str> {
    Some(match class {
        "Bucklers" => "armour.buckler",
        "Charms" => "flask.charm",
        "Crest Shields" => "armour.crestshield",
        "Crossbows" => "weapon.crossbow",
        "Flails" => "weapon.flail",
        "Foci" => "armour.focus",
        "Quarterstaves" => "weapon.warstaff",
        "Spears" => "weapon.spear",
        "Talismans" => "weapon.talisman",
        "Targes" => "armour.targe",
        "Tower Shields" => "armour.towershield",
        "Traps" => "weapon.trap",
        "Waystones" => "map.waystone",
        _ => return None,
    })
}
