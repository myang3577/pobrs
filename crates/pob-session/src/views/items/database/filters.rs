//! The filters of the item databases (upstream `ItemDBControl.lua`).

use std::collections::BTreeSet;

use pob_core::Game;
use pob_data_gen::game_data::SHIELD_TYPES;
use pob_format::search::{LineTest, SearchQuery, Subject};

use super::CatalogItem;
use super::slot_match::{SlotRules, catalog_item_matches_slot};
use crate::BuildView;
use crate::views::items::card::item_modifier_text;

/// The choice of the league filter for items that every league has.
pub const NO_LEAGUE: &str = "No league";
const NOT_OBTAINABLE: &str = "No longer obtainable";
const RACE_LEAGUE: &str = "Race Events";

/// Where the search looks.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SearchMode {
    /// Names, item types, and item text.
    #[default]
    Anywhere,
    /// Names and bases.
    Names,
    /// Modifiers of all variants.
    Modifiers,
}

impl SearchMode {
    /// The choices, in drop-down order.
    pub const ALL: [Self; 3] = [Self::Anywhere, Self::Names, Self::Modifiers];

    /// Label in the drop-down.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Anywhere => "Anywhere",
            Self::Names => "Names",
            Self::Modifiers => "Modifiers",
        }
    }
}

/// What the character must be able to use.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum RequirementFilter {
    /// Every item.
    #[default]
    Any,
    /// Items of the level of the character.
    Level,
    /// Items that the attributes of the character allow.
    Attributes,
    /// Items that the level and the attributes allow.
    Useable,
}

impl RequirementFilter {
    /// The choices, in drop-down order.
    pub const ALL: [Self; 4] = [Self::Any, Self::Level, Self::Attributes, Self::Useable];

    /// Label in the drop-down.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Any => "Any requirements",
            Self::Level => "Current level",
            Self::Attributes => "Current attributes",
            Self::Useable => "Current useable",
        }
    }
}

/// Where the item comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SourceFilter {
    /// Items that a player can still get.
    #[default]
    Obtainable,
    /// Every item.
    Any,
    /// Items that a player can no longer get.
    Unobtainable,
    /// Vendor recipe items.
    Vendor,
    /// Items that an upgrade gives.
    Upgraded,
    /// Items that unique bosses drop.
    Boss,
    /// Items that a Vaal Orb gives.
    Corruption,
    /// Items of the core drop pool (`PoE` 1).
    Core,
}

impl SourceFilter {
    /// Label in the drop-down.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Obtainable => "Obtainable",
            Self::Any => "Any source",
            Self::Unobtainable => "Unobtainable",
            Self::Vendor => "Vendor Recipe",
            Self::Upgraded => "Upgraded",
            Self::Boss => "Boss Item",
            Self::Corruption => "Corruption",
            Self::Core => "Core Drop Pool",
        }
    }

    fn matches(self, item: &CatalogItem) -> bool {
        let source = item.source.as_deref();
        let has = |text: &str| source.is_some_and(|source| source.contains(text));
        let unobtainable =
            source == Some(NOT_OBTAINABLE) || item.league.as_deref() == Some(RACE_LEAGUE);
        match self {
            Self::Any => true,
            Self::Boss => has("Drops from unique"),
            Self::Core => source.is_none(),
            Self::Corruption => has("Vaal Orb"),
            Self::Obtainable => !unobtainable,
            Self::Unobtainable => unobtainable,
            Self::Upgraded => has("Upgraded from"),
            Self::Vendor => source == Some("Vendor Recipe"),
        }
    }
}

const BASE_SOURCES: &[SourceFilter] = &[
    SourceFilter::Obtainable,
    SourceFilter::Any,
    SourceFilter::Unobtainable,
    SourceFilter::Vendor,
    SourceFilter::Upgraded,
    SourceFilter::Boss,
    SourceFilter::Corruption,
];
const POE1_SOURCES: &[SourceFilter] = &[
    SourceFilter::Obtainable,
    SourceFilter::Any,
    SourceFilter::Unobtainable,
    SourceFilter::Vendor,
    SourceFilter::Upgraded,
    SourceFilter::Boss,
    SourceFilter::Corruption,
    SourceFilter::Core,
];

/// The source filter choices of `game`. `PoE` 2 has no Core Drop Pool.
#[must_use]
pub const fn sources_for_game(game: Game) -> &'static [SourceFilter] {
    match game {
        Game::Poe1 => POE1_SOURCES,
        Game::Poe2 => BASE_SOURCES,
    }
}

const POE1_SLOT_FILTERS: &[&str] = &[
    "Weapon 1",
    "Weapon 2",
    "Helmet",
    "Body Armour",
    "Gloves",
    "Boots",
    "Amulet",
    "Ring",
    "Belt",
    "Jewel",
    "Flask",
    "Graft 1",
    "Graft 2",
    "Head",
    "Body",
    "Arm",
    "Leg",
];
const POE2_SLOT_FILTERS: &[&str] = &[
    "Weapon 1",
    "Weapon 2",
    "Helmet",
    "Body Armour",
    "Gloves",
    "Boots",
    "Amulet",
    "Ring",
    "Belt",
    "Jewel",
];

/// The slot filter choices of `game` after `Any slot` (`ItemDBControl.lua`).
#[must_use]
pub const fn slot_filters_for_game(game: Game) -> &'static [&'static str] {
    match game {
        Game::Poe1 => POE1_SLOT_FILTERS,
        Game::Poe2 => POE2_SLOT_FILTERS,
    }
}

/// The filters of a database.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct DatabaseFilters {
    /// Search text in the syntax of `pob_format::search`.
    pub query: String,
    /// Where the search looks.
    pub search_mode: SearchMode,
    /// An item type, a group of item types, or empty for any type.
    pub item_type: String,
    /// A slot filter, or empty for any slot.
    pub slot: String,
    /// A league, [`NO_LEAGUE`], or empty for any league.
    pub league: String,
    /// What the character must be able to use.
    pub requirement: RequirementFilter,
    /// Where the item comes from.
    pub source: SourceFilter,
}

/// The level and attributes of the character, which limit the items that it can use.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct CharacterLimits {
    /// Character level.
    pub level: f64,
    /// Strength.
    pub strength: f64,
    /// Dexterity.
    pub dexterity: f64,
    /// Intelligence.
    pub intelligence: f64,
}

impl CharacterLimits {
    /// The limits of the character of `build`. A missing stat reads as zero.
    #[must_use]
    pub fn of(build: Option<&BuildView>) -> Self {
        let Some(build) = build else {
            return Self::default();
        };
        let stat = |name: &str| build.stats.get(name).copied().unwrap_or(0.0);
        Self {
            level: f64::from(build.level),
            strength: stat("Str"),
            dexterity: stat("Dex"),
            intelligence: stat("Int"),
        }
    }
}

const ARMOR_TYPES: &[&str] = &["Body Armour", "Boots", "Focus", "Gloves", "Helmet"];
const JEWELRY_TYPES: &[&str] = &["Amulet", "Belt", "Ring"];
/// Groups of item types that the type filter lists before the item types.
const TYPE_GROUPS: &[&str] = &[
    "Armour",
    "Jewellery",
    "One Handed Melee",
    "Two Handed Melee",
];

/// Whether `item` is of the item type or the type group `filter`. The melee groups take the melee
/// weapon types (`data.weaponTypeInfo`).
fn matches_type(item: &CatalogItem, filter: &str) -> bool {
    let item_type = item.item_type.as_str();
    let melee = |one_hand: bool| {
        item.weapon_type
            .as_ref()
            .is_some_and(|kind| kind.melee && kind.one_hand == one_hand)
    };
    match filter {
        "" => true,
        "Armour" => ARMOR_TYPES.contains(&item_type) || SHIELD_TYPES.contains(&item_type),
        "Jewellery" => JEWELRY_TYPES.contains(&item_type),
        "One Handed Melee" => melee(true),
        "Two Handed Melee" => melee(false),
        _ => item_type == filter,
    }
}

fn leagues_of(item: &CatalogItem) -> impl Iterator<Item = &str> {
    item.league
        .as_deref()
        .unwrap_or_default()
        .split(',')
        .map(str::trim)
        .filter(|league| !league.is_empty())
}

fn matches_league(item: &CatalogItem, league: &str) -> bool {
    match league {
        "" => true,
        NO_LEAGUE => item.league.is_none(),
        _ => leagues_of(item).any(|known| known == league),
    }
}

fn matches_requirement(
    item: &CatalogItem,
    filter: RequirementFilter,
    limits: &CharacterLimits,
) -> bool {
    let level = f64::from(item.req_level) <= limits.level;
    let attributes = f64::from(item.req_str) <= limits.strength
        && f64::from(item.req_dex) <= limits.dexterity
        && f64::from(item.req_int) <= limits.intelligence;
    match filter {
        RequirementFilter::Any => true,
        RequirementFilter::Level => level,
        RequirementFilter::Attributes => attributes,
        RequirementFilter::Useable => level && attributes,
    }
}

/// Every line of a catalog item: its name, base name, item type, and raw lines.
struct ItemAnywhere<'a>(&'a CatalogItem);

impl Subject for ItemAnywhere<'_> {
    fn any_line(&self, _: Option<&'static str>, test: &LineTest) -> bool {
        test.matches(&self.0.name)
            || test.matches(&self.0.base_name)
            || test.matches(&self.0.item_type)
            || self.0.raw.lines().any(|line| test.matches(line))
    }
}

/// Each line of newline-separated item modifier text.
struct ModifierLines<'a>(&'a str);

impl Subject for ModifierLines<'_> {
    fn any_line(&self, _: Option<&'static str>, test: &LineTest) -> bool {
        self.0.lines().any(|line| test.matches(line))
    }
}

/// Whether the lines of `item` that `mode` searches match `query`.
fn matches_query(item: &CatalogItem, query: &SearchQuery, mode: SearchMode) -> bool {
    if query.is_empty() {
        return true;
    }
    match mode {
        SearchMode::Names => query.matches_text(&[&item.name, &item.base_name]),
        SearchMode::Modifiers => {
            let modifiers = item_modifier_text(&item.raw);
            query.matches(&ModifierLines(&modifiers))
        }
        SearchMode::Anywhere => query.matches(&ItemAnywhere(item)),
    }
}

/// The test that an item of a build with `rules` passes each filter of `filters`.
pub fn item_filter<'a>(
    filters: &'a DatabaseFilters,
    limits: &'a CharacterLimits,
    rules: SlotRules,
) -> impl Fn(&CatalogItem) -> bool + 'a {
    let query = SearchQuery::parse(&filters.query);
    move |item| {
        catalog_item_matches_slot(rules, &filters.slot, item)
            && matches_type(item, &filters.item_type)
            && matches_league(item, &filters.league)
            && filters.source.matches(item)
            && matches_requirement(item, filters.requirement, limits)
            && matches_query(item, &query, filters.search_mode)
    }
}

/// The type filter choices after `Any type`: the groups of item types, then the item types.
#[must_use]
pub fn type_options<'a>(items: impl IntoIterator<Item = &'a CatalogItem>) -> Vec<String> {
    let types: BTreeSet<&str> = items
        .into_iter()
        .map(|item| item.item_type.as_str())
        .filter(|item_type| !item_type.is_empty())
        .collect();
    TYPE_GROUPS
        .iter()
        .copied()
        .chain(types)
        .map(str::to_owned)
        .collect()
}

/// The league filter choices after `Any league`: [`NO_LEAGUE`], then the leagues by name.
#[must_use]
pub fn league_options<'a>(items: impl IntoIterator<Item = &'a CatalogItem>) -> Vec<String> {
    let leagues: BTreeSet<&str> = items.into_iter().flat_map(leagues_of).collect();
    std::iter::once(NO_LEAGUE)
        .chain(leagues)
        .map(str::to_owned)
        .collect()
}
