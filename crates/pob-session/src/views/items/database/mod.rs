//! The item databases of the Gear page (upstream `ItemDBControl`): the unique items, the rare
//! templates, and the `PoE` 1 Viscera, their filters, their row names, and their sort.

mod filters;
mod slot_match;
pub mod upgrades;
#[cfg(test)]
mod upgrades_tests;

use pob_build::{RareItemOption, UniqueItemOption};
use pob_core::Game;
use pob_data_gen::game_data::WeaponTypeDef;

pub use self::filters::{
    CharacterLimits, DatabaseFilters, NO_LEAGUE, RequirementFilter, SearchMode, SourceFilter,
    item_filter, league_options, slot_filters_for_game, sources_for_game, type_options,
};
pub use self::slot_match::{SlotRules, catalog_item_matches_slot};
use super::card::{ItemRarity, item_rarity};
use super::without_parenthesized_suffix;

/// An item database of the Gear page.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DatabaseKind {
    /// Unique items.
    Unique,
    /// Rare item templates.
    Rare,
    /// `PoE` 1 Viscera templates.
    Viscera,
}

impl DatabaseKind {
    /// Label of the database in a list of sources.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Unique => "Uniques",
            Self::Rare => "Rare templates",
            Self::Viscera => "Viscera",
        }
    }

    /// Noun that starts the names of the controls of the database.
    #[must_use]
    pub const fn noun(self) -> &'static str {
        match self {
            Self::Unique => "Unique",
            Self::Rare => "Rare",
            Self::Viscera => "Viscera",
        }
    }

    /// The databases of `game`, in selector order.
    #[must_use]
    pub const fn for_game(game: Game) -> &'static [Self] {
        match game {
            Game::Poe1 => &[Self::Unique, Self::Rare, Self::Viscera],
            Game::Poe2 => &[Self::Unique, Self::Rare],
        }
    }
}

/// An item of a database.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CatalogItem {
    /// Item name, for example `Headhunter`.
    pub name: String,
    /// Base item name.
    pub base_name: String,
    /// Upstream metadata path of the base item, when known.
    pub base_id: Option<String>,
    /// Item type of the base, for example `Belt`.
    pub item_type: String,
    /// Subtype of the base, such as `Life` or `Mana` for flasks.
    pub sub_type: Option<String>,
    /// Item text.
    pub raw: String,
    /// Leagues that have the item, separated by commas. `None` when every league has it.
    pub league: Option<String>,
    /// Where the item comes from.
    pub source: Option<String>,
    /// Required character level.
    pub req_level: u32,
    /// Required strength.
    pub req_str: u32,
    /// Required dexterity.
    pub req_dex: u32,
    /// Required intelligence.
    pub req_int: u32,
    /// Lines of the text that give the base of each variant.
    pub base_lines: Vec<String>,
    /// Primary equipment slot of the item class.
    pub default_slot: Option<String>,
    /// The weapon type of the item type (`data.weaponTypeInfo`). Absent for other item types.
    pub weapon_type: Option<WeaponTypeDef>,
}

impl CatalogItem {
    fn from_base(
        (name, base_name, item_type, raw): (String, String, String, String),
        (base_id, sub_type, default_slot, weapon_type): (
            Option<String>,
            Option<String>,
            Option<String>,
            Option<WeaponTypeDef>,
        ),
    ) -> Self {
        Self {
            name,
            base_name,
            base_id,
            item_type,
            sub_type,
            raw,
            league: None,
            source: None,
            req_level: 0,
            req_str: 0,
            req_dex: 0,
            req_int: 0,
            base_lines: Vec::new(),
            default_slot,
            weapon_type,
        }
    }
}

impl From<UniqueItemOption> for CatalogItem {
    fn from(option: UniqueItemOption) -> Self {
        let item = option.item;
        Self {
            league: item.league,
            source: item.source,
            req_level: item.req_level,
            req_str: item.req_str,
            req_dex: item.req_dex,
            req_int: item.req_int,
            base_lines: option.base_lines,
            ..Self::from_base(
                (item.name, item.base_name, item.item_type, item.raw),
                (
                    option.base_id,
                    option.sub_type,
                    option.default_slot,
                    option.weapon_type,
                ),
            )
        }
    }
}

/// Rare templates and Viscera have no league, source, or requirements to filter by.
impl From<RareItemOption> for CatalogItem {
    fn from(option: RareItemOption) -> Self {
        let item = option.item;
        Self::from_base(
            (item.name, item.base_name, item.item_type, item.raw),
            (
                option.base_id,
                option.sub_type,
                option.default_slot,
                option.weapon_type,
            ),
        )
    }
}

/// The row name of upstream `item.name`: `<name>, <base>` for rare and unique items, without a
/// ` (…)` suffix of the base.
#[must_use]
pub fn database_row_name(item: &CatalogItem) -> String {
    match item_rarity(&item.raw) {
        ItemRarity::Normal | ItemRarity::Magic => item.name.clone(),
        ItemRarity::Rare | ItemRarity::Unique => format!(
            "{}, {}",
            item.name,
            without_parenthesized_suffix(&item.base_name)
        ),
    }
}

/// The name without the article, as the list of `PoB` sorts it.
fn sort_name(item: &CatalogItem) -> String {
    item.name
        .strip_prefix("The ")
        .unwrap_or(&item.name)
        .to_lowercase()
}
