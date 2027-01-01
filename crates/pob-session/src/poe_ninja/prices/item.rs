//! The items that poe.ninja has prices for, the file with the price, and the line of the file.

use pob_core::Game;

use super::overview::Line;
use crate::assets::item_art::is_same_name;
use crate::views::items::clipboard::game_item::{GameItem, GameItemRarity, GameItemState};

/// The item level from which poe.ninja has one price for all levels.
const TOP_ITEM_LEVEL: u32 = 86;

/// The lowest item level of a base that poe.ninja has prices for.
const LOWEST_ITEM_LEVEL: u32 = 82;

/// Unique items whose price depends on a mod that poe.ninja does not name in the line.
const PRICED_BY_MOD: [&str; 2] = ["Forbidden Flame", "Forbidden Flesh"];

/// The states that give an item another price than the one of poe.ninja.
const UNPRICED_STATES: [GameItemState; 6] = [
    GameItemState::TwiceCorrupted,
    GameItemState::Mirrored,
    GameItemState::Split,
    GameItemState::Synthesised,
    GameItemState::Sanctified,
    GameItemState::Foil,
];

/// Fewer links than this do not change the price.
const PRICED_LINKS: u32 = 5;

/// The influences of a `PoE` 1 item that poe.ninja has prices for, with their names there.
const INFLUENCES: [(GameItemState, &str); 6] = [
    (GameItemState::Shaper, "Shaper"),
    (GameItemState::Elder, "Elder"),
    (GameItemState::Crusader, "Crusader"),
    (GameItemState::Redeemer, "Redeemer"),
    (GameItemState::Warlord, "Warlord"),
    (GameItemState::Hunter, "Hunter"),
];

/// The bosses that an implicit mod adds to a map, as the game writes them in the mod.
const MAP_BOSSES: [(&str, &str); 8] = [
    ("Map is occupied by The Constrictor", "The Constrictor"),
    ("Map is occupied by The Enslaver", "The Enslaver"),
    ("Map is occupied by The Eradicator", "The Eradicator"),
    ("Map is occupied by The Purifier", "The Purifier"),
    ("Map contains Al-Hezmin's Citadel", "Al-Hezmin"),
    ("Map contains Baran's Citadel", "Baran"),
    ("Map contains Drox's Citadel", "Drox"),
    ("Map contains Veritania's Citadel", "Veritania"),
];

/// What the price of an item depends on. Names are those of the item text of the game.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NinjaItem<'a> {
    /// A unique item of both games. The name of an unidentified one is known when its base has
    /// one unique item, or after the user chose it.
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
        /// The name, such as `Awakened Enlighten Support` or `Vaal Arc of Surging`.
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
        /// The states of the item, with its influences.
        states: &'a [GameItemState],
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
    /// A captured beast of `PoE` 1.
    Beast {
        /// The species, such as `Vivid Vulture`.
        species: &'a str,
    },
    /// A precursor tablet of `PoE` 2 that is not unique.
    Tablet {
        /// The base type, such as `Delirium Tablet`.
        base_type: &'a str,
        /// The rarity.
        rarity: GameItemRarity,
        /// Whether the tablet is corrupted.
        corrupted: bool,
    },
}

/// An item of a list, of which only the name is known.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ListedItem<'a> {
    /// The type of the item on poe.ninja, such as `UniqueJewel`.
    pub kind: &'a str,
    /// The name.
    pub name: &'a str,
    /// The variant on poe.ninja, such as `4 Flasks`. `None` for an item with one variant, or when
    /// the lowest price of all variants is right.
    pub variant: Option<&'a str>,
}

impl ListedItem<'_> {
    /// Whether `line` can have the price of the item. An item that a player can make magic or rare
    /// is normal.
    pub(super) fn matches(&self, line: &Line) -> bool {
        let variant = line.variant.as_deref();
        is_same_name(&line.name, self.name)
            && self.variant.map_or_else(
                || !matches!(variant, Some("Magic" | "Rare")),
                |named| variant == Some(named),
            )
    }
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

impl<'a> NinjaItem<'a> {
    /// What the price of `item` of `game` depends on. `None` for an item that poe.ninja has no
    /// price for, for example because its price depends on its mods.
    #[must_use]
    pub fn of(game: Game, item: &'a GameItem) -> Option<Self> {
        let facts = &item.facts;
        let base_type = item.base_type.as_str();
        let corrupted = facts.has(GameItemState::Corrupted);
        if UNPRICED_STATES.iter().any(|state| facts.has(*state)) {
            return None;
        }
        let links = u32::try_from(facts.links).ok()?;
        let priced = match (item.rarity, item.class.as_str(), game) {
            _ if item.is_beast() => Some(Self::Beast { species: base_type }),
            (GameItemRarity::Unique, item_class, _) => Some(Self::Unique {
                item_class,
                name: item
                    .title
                    .as_deref()
                    .filter(|name| !PRICED_BY_MOD.contains(name))?,
                base_type,
                links,
                corrupted,
            }),
            (GameItemRarity::Gem, _, Game::Poe1) => Some(Self::Gem {
                name: base_type,
                level: facts.gem_level?,
                quality: facts.quality.unwrap_or(0),
                corrupted,
            }),
            (_, "Maps", Game::Poe1) => {
                let mut bosses = MAP_BOSSES.iter();
                let boss = bosses.find(|(line, _)| item.text.contains(line));
                Some(Self::Map {
                    base_type,
                    boss: boss.map(|(_, name)| *name),
                })
            }
            (rarity, "Tablet", Game::Poe2) => Some(Self::Tablet {
                base_type,
                rarity,
                corrupted,
            }),
            (GameItemRarity::Normal, _, Game::Poe1)
                if links < PRICED_LINKS && !base_type.ends_with("Cluster Jewel") =>
            {
                Some(Self::Base {
                    base_type,
                    item_level: facts
                        .item_level
                        .filter(|level| *level >= LOWEST_ITEM_LEVEL)?,
                    states: &facts.states,
                    corrupted,
                })
            }
            _ => None,
        };
        priced.filter(|priced| priced.file(game).is_some())
    }
}

impl NinjaItem<'_> {
    /// The file with the price of the item. `None` when poe.ninja has no such items in `game`.
    pub(super) fn file(&self, game: Game) -> Option<PriceFile> {
        match (self, game) {
            (Self::Unique { item_class, .. }, _) => unique_file(game, item_class),
            (Self::Gem { .. }, Game::Poe1) => Some(file("SkillGem", "skill-gems")),
            (Self::Base { .. }, Game::Poe1) => Some(file("BaseType", "base-types")),
            (Self::Map { .. }, Game::Poe1) => Some(file("Map", "maps")),
            (Self::Beast { .. }, Game::Poe1) => Some(file("Beast", "beasts")),
            (Self::Tablet { .. }, Game::Poe2) => {
                Some(file("PrecursorTablets", "precursor-tablets"))
            }
            _ => None,
        }
    }

    /// Whether a variant of a line can be a difference that the item does not tell, such as the
    /// number of passive skills of a jewel.
    pub(super) const fn has_unknown_variant(&self) -> bool {
        matches!(self, Self::Unique { .. })
    }

    /// Whether `line` can have the price of the item.
    pub(super) fn matches(&self, line: &Line) -> bool {
        let variant = line.variant.as_deref();
        // The unique items of PoE 1 do not tell whether the price is for a corrupted item.
        let is_corruption = |corrupted| line.corrupted.is_none_or(|priced| priced == corrupted);
        match *self {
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
                    && is_corruption(corrupted)
            }
            Self::Gem {
                name,
                level,
                quality,
                corrupted,
            } => {
                is_gem(&line.name, name)
                    && line.gem_level == Some(level)
                    && line.gem_quality.unwrap_or(0) == quality
                    && line.corrupted.unwrap_or(false) == corrupted
            }
            Self::Base {
                base_type,
                item_level,
                states,
                corrupted,
            } => {
                line.name == base_type
                    && line.level_required == Some(item_level.min(TOP_ITEM_LEVEL))
                    && has_influences(variant, states)
                    && !corrupted
            }
            Self::Beast { species } => line.name == species,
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

/// Whether `line` is the name that poe.ninja has for the gem `name`. It names `Vaal Arc of Surging`
/// as `Vaal Arc (Arc of Surging)`.
fn is_gem(line: &str, name: &str) -> bool {
    let transfigured = || {
        let skill = line.strip_suffix(')')?.split_once(" (")?.1;
        Some(name.strip_prefix("Vaal ")? == skill)
    };
    line == name || transfigured().unwrap_or(false)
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

/// Whether the variant of a base type, such as `Shaper/Hunter`, has exactly the influences of
/// `states`.
fn has_influences(variant: Option<&str>, states: &[GameItemState]) -> bool {
    let named: Vec<&str> = variant.map_or_else(Vec::new, |variant| variant.split('/').collect());
    let is_known = |name: &&str| INFLUENCES.iter().any(|(_, known)| known == name);
    INFLUENCES
        .iter()
        .all(|(state, name)| named.contains(name) == states.contains(state))
        && named.iter().all(is_known)
}

/// The type on poe.ninja of a unique item whose base has the type `item_type` of the game data,
/// such as `Belt`.
pub(crate) fn unique_kind(game: Game, item_type: &str) -> Option<&'static str> {
    let item_class = match item_type {
        "Amulet" | "Belt" | "Ring" => "Rings",
        "Body Armour" | "Boots" | "Buckler" | "Crest Shield" | "Focus" | "Gloves" | "Helmet"
        | "Quiver" | "Shield" | "Targe" | "Tower Shield" => "Boots",
        "Flask" => "Life Flasks",
        "Jewel" => "Jewels",
        "Tincture" => "Tinctures",
        "Charm" => "Charms",
        _ => "Bows",
    };
    unique_file(game, item_class).map(|file| file.kind)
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
