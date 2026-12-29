//! The trade category of the item classes that the game writes.

use pob_core::Game;

use crate::views::items::clipboard::game_item::GameItem;

/// The trade category of `item`. `None` for a class that the trade site finds by the base type.
pub(super) fn category(game: Game, item: &GameItem) -> Option<&'static str> {
    if item.class == "Jewels" && item.base_type.ends_with("Cluster Jewel") {
        return Some("jewel.cluster");
    }
    let class = item.class.as_str();
    shared_category(class).or_else(|| match game {
        Game::Poe1 => poe1_category(class),
        Game::Poe2 => poe2_category(class),
    })
}

/// Whether the base of an item of `category` says more than its category.
pub(super) fn is_searched_by_base(category: &str) -> bool {
    matches!(
        category,
        "flask" | "flask.charm" | "tincture" | "jewel.cluster" | "azmeri.charm"
    )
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
        "Hybrid Flasks" | "Utility Flasks" => "flask",
        "Rune Daggers" => "weapon.runedagger",
        "Thrusting One Hand Swords" => "weapon.onesword",
        "Tinctures" => "tincture",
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
