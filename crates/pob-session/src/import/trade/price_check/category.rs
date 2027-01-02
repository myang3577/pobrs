//! The trade category of the item classes that the game writes.

use pob_core::Game;

use crate::views::items::clipboard::game_item::GameItem;

/// The start of the categories of the items for the members of a heist.
pub(super) const HEIST_EQUIPMENT: &str = "heistequipment.";

/// The implicit mod that sets a `PoE` 2 Trarthan Cannon apart from bolt crossbows.
pub(super) const CANNON_IMPLICIT: &str = "Cannot load or fire Ammunition";

/// The trade category of `item`. `None` for a class that the trade site finds by the base type.
pub(super) fn category(game: Game, item: &GameItem) -> Option<&'static str> {
    if item.class == "Jewels" && item.base_type.ends_with("Cluster Jewel") {
        return Some("jewel.cluster");
    }
    if item.class.ends_with("Relics") {
        return Some("sanctum.relic");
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

/// Whether the base of an item of `category` says more than its category, so the stats search
/// already has its base and its mods.
pub(super) fn is_searched_by_base(game: Game, category: &str) -> bool {
    category.starts_with(HEIST_EQUIPMENT)
        || (game == Game::Poe2 && category == "sanctum.relic")
        || matches!(
            category,
            "flask" | "flask.charm" | "tincture" | "jewel.cluster" | "azmeri.charm"
        )
}

/// Whether `item` is a `PoE` 2 Trarthan Cannon, which fires grenades rather than bolts.
pub(super) fn is_trarthan_cannon(game: Game, item: &GameItem) -> bool {
    game == Game::Poe2
        && (item.base_type == "Trarthan Cannon"
            || item
                .mods
                .iter()
                .flat_map(|found| &found.lines)
                .any(|line| line.text == CANNON_IMPLICIT))
}

/// Whether the stats search of `item` keeps its base type instead of searching its whole category.
pub(super) fn uses_base_in_stats(game: Game, item: &GameItem, category: &str) -> bool {
    is_searched_by_base(game, category) || is_trarthan_cannon(game, item)
}

/// Whether `category` is a weapon or off-hand for casters or minions.
pub(super) fn is_caster_or_minion_gear(game: Game, category: Option<&str>) -> bool {
    matches!(
        category,
        Some(
            "weapon.wand"
                | "weapon.sceptre"
                | "weapon.staff"
                | "weapon.runedagger"
                | "armour.focus"
        )
    ) || (game == Game::Poe1 && category == Some("weapon.dagger"))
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
