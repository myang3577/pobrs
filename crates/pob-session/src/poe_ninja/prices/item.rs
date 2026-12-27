//! The items that poe.ninja has prices for, the file with the price, and the line of the file.

use pob_core::Game;

use super::overview::Line;
use crate::views::items::clipboard::game_item::GameItemRarity;

/// The item level from which poe.ninja has one price for all levels.
const TOP_ITEM_LEVEL: u32 = 86;

/// Fewer links than this do not change the price.
const PRICED_LINKS: u32 = 5;

/// An influence of a `PoE` 1 item that poe.ninja has prices for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum NinjaInfluence {
    /// Shaper.
    Shaper,
    /// Elder.
    Elder,
    /// Crusader.
    Crusader,
    /// Redeemer.
    Redeemer,
    /// Warlord.
    Warlord,
    /// Hunter.
    Hunter,
}

impl NinjaInfluence {
    const ALL: [Self; 6] = [
        Self::Shaper,
        Self::Elder,
        Self::Crusader,
        Self::Redeemer,
        Self::Warlord,
        Self::Hunter,
    ];

    const fn name(self) -> &'static str {
        match self {
            Self::Shaper => "Shaper",
            Self::Elder => "Elder",
            Self::Crusader => "Crusader",
            Self::Redeemer => "Redeemer",
            Self::Warlord => "Warlord",
            Self::Hunter => "Hunter",
        }
    }
}

/// What the price of an item depends on. Names are those of the item text of the game.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NinjaItem<'a> {
    /// An identified unique item of both games.
    Unique {
        /// The item class, such as `Rings`.
        item_class: &'a str,
        /// The name.
        name: &'a str,
        /// The base type.
        base_type: &'a str,
        /// Number of linked sockets in the largest group. 0 for an item without sockets.
        links: u32,
        /// Whether the item is corrupted.
        corrupted: bool,
    },
    /// A gem of `PoE` 1.
    Gem {
        /// The name, such as `Awakened Enlighten Support`.
        name: &'a str,
        /// The level without bonuses.
        level: u32,
        /// The quality in percent.
        quality: u32,
        /// Whether the gem is corrupted.
        corrupted: bool,
    },
    /// An item of `PoE` 1 that is not unique, as a base for crafting.
    Base {
        /// The base type.
        base_type: &'a str,
        /// The item level.
        item_level: u32,
        /// The influences, in any order.
        influences: &'a [NinjaInfluence],
        /// Whether the item is corrupted.
        corrupted: bool,
    },
    /// A map of `PoE` 1 that is not unique.
    Map {
        /// The base type, such as `Map (Tier 16)` or `Vaal Temple Map`.
        base_type: &'a str,
        /// The boss that an implicit mod adds, such as `The Purifier` or `Baran`. The map has
        /// another price then.
        boss: Option<&'a str>,
    },
    /// A precursor tablet of `PoE` 2 that is not unique.
    Tablet {
        /// The base type, such as `Delirium Precursor Tablet`.
        base_type: &'a str,
        /// The rarity.
        rarity: GameItemRarity,
        /// Whether the tablet is corrupted.
        corrupted: bool,
    },
}

/// A file of poe.ninja with the prices of one type of items.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct PriceFile {
    /// The type in the request.
    pub(super) kind: &'static str,
    /// The type in the address of the page.
    pub(super) page: &'static str,
}

const fn file(kind: &'static str, page: &'static str) -> PriceFile {
    PriceFile { kind, page }
}

impl NinjaItem<'_> {
    /// The file with the price of the item. `None` when poe.ninja has no such items in `game`.
    pub(super) fn file(&self, game: Game) -> Option<PriceFile> {
        match (self, game) {
            (Self::Unique { item_class, .. }, _) => unique_file(game, item_class),
            (Self::Gem { .. }, Game::Poe1) => Some(file("SkillGem", "skill-gems")),
            (Self::Base { .. }, Game::Poe1) => Some(file("BaseType", "base-types")),
            (Self::Map { .. }, Game::Poe1) => Some(file("Map", "maps")),
            (Self::Tablet { .. }, Game::Poe2) => {
                Some(file("PrecursorTablets", "precursor-tablets"))
            }
            _ => None,
        }
    }

    /// Whether `line` has the price of the item.
    pub(super) fn matches(&self, line: &Line) -> bool {
        let variant = line.variant.as_deref();
        // The unique items of PoE 1 do not tell whether the price is for a corrupted item.
        let is_corruption = |corrupted| line.corrupted.is_none_or(|priced| priced == corrupted);
        match *self {
            // A variant is a roll of the item that its other facts do not tell.
            Self::Unique {
                name,
                base_type,
                links,
                corrupted,
                ..
            } => {
                line.name == name
                    && line
                        .base_type
                        .as_deref()
                        .is_none_or(|base| base == base_type)
                    && line.links == Some(links).filter(|links| *links >= PRICED_LINKS)
                    && variant.is_none()
                    && is_corruption(corrupted)
            }
            Self::Gem {
                name,
                level,
                quality,
                corrupted,
            } => {
                line.name == name
                    && line.gem_level == Some(level)
                    && line.gem_quality.unwrap_or(0) == quality
                    && line.corrupted.unwrap_or(false) == corrupted
            }
            Self::Base {
                base_type,
                item_level,
                influences,
                corrupted,
            } => {
                line.name == base_type
                    && line.level_required == Some(item_level.min(TOP_ITEM_LEVEL))
                    && has_influences(variant, influences)
                    && !corrupted
            }
            Self::Map { base_type, boss } => match boss {
                Some(boss) => {
                    line.name
                        .strip_prefix(boss)
                        .and_then(|rest| rest.strip_prefix(' '))
                        == Some(base_type)
                }
                None => line.name == base_type,
            },
            Self::Tablet {
                base_type,
                rarity,
                corrupted,
            } => {
                line.name == base_type
                    && variant.is_none_or(|variant| Some(variant) == rarity_name(rarity))
                    && is_corruption(corrupted)
            }
        }
    }
}

/// The variant of a tablet with `rarity`.
const fn rarity_name(rarity: GameItemRarity) -> Option<&'static str> {
    match rarity {
        GameItemRarity::Normal => Some("Normal"),
        GameItemRarity::Magic => Some("Magic"),
        GameItemRarity::Rare => Some("Rare"),
        _ => None,
    }
}

/// Whether the variant of a base type, such as `Shaper/Hunter`, is exactly `influences`.
fn has_influences(variant: Option<&str>, influences: &[NinjaInfluence]) -> bool {
    let named: Vec<&str> = variant.map_or_else(Vec::new, |variant| variant.split('/').collect());
    NinjaInfluence::ALL
        .iter()
        .all(|influence| named.contains(&influence.name()) == influences.contains(influence))
        && named.iter().all(|name| {
            NinjaInfluence::ALL
                .iter()
                .any(|known| known.name() == *name)
        })
}

/// The file with the unique items of the class `item_class`.
fn unique_file(game: Game, item_class: &str) -> Option<PriceFile> {
    let (poe1, poe2) = match item_class {
        "Amulets" | "Belts" | "Rings" => (
            Some(file("UniqueAccessory", "unique-accessories")),
            Some(file("UniqueAccessories", "unique-accessories")),
        ),
        "Body Armours" | "Boots" | "Bucklers" | "Crest Shields" | "Foci" | "Gloves" | "Helmets"
        | "Quivers" | "Shields" | "Targes" | "Tower Shields" => (
            Some(file("UniqueArmour", "unique-armours")),
            Some(file("UniqueArmours", "unique-armours")),
        ),
        "Hybrid Flasks" | "Life Flasks" | "Mana Flasks" | "Utility Flasks" => (
            Some(file("UniqueFlask", "unique-flasks")),
            Some(file("UniqueFlasks", "unique-flasks")),
        ),
        "Abyss Jewels" | "Jewels" => (
            Some(file("UniqueJewel", "unique-jewels")),
            Some(file("UniqueJewels", "unique-jewels")),
        ),
        "Relics" | "Sanctum Relics" => (
            Some(file("UniqueRelic", "unique-relics")),
            Some(file("UniqueSanctumRelics", "unique-sanctum-relics")),
        ),
        "Maps" => (Some(file("UniqueMap", "unique-maps")), None),
        "Tinctures" => (Some(file("UniqueTincture", "unique-tinctures")), None),
        "Charms" => (None, Some(file("UniqueCharms", "unique-charms"))),
        "Tablet" => (None, Some(file("UniqueTablets", "unique-tablets"))),
        "Bows"
        | "Claws"
        | "Crossbows"
        | "Daggers"
        | "Fishing Rods"
        | "Flails"
        | "One Hand Axes"
        | "One Hand Maces"
        | "One Hand Swords"
        | "Quarterstaves"
        | "Rune Daggers"
        | "Sceptres"
        | "Spears"
        | "Staves"
        | "Talismans"
        | "Thrusting One Hand Swords"
        | "Traps"
        | "Two Hand Axes"
        | "Two Hand Maces"
        | "Two Hand Swords"
        | "Wands"
        | "Warstaves" => (
            Some(file("UniqueWeapon", "unique-weapons")),
            Some(file("UniqueWeapons", "unique-weapons")),
        ),
        _ => (None, None),
    };
    match game {
        Game::Poe1 => poe1,
        Game::Poe2 => poe2,
    }
}
