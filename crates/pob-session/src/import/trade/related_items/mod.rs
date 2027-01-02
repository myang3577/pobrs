//! The groups of items that belong together, such as the keys of a boss and what it drops, for the
//! panel beside a price check.
//!
//! The groups are in `poe1.json` and `poe2.json`. A new group needs only an entry in `groups`.
//! `GroupFile` describes the format.

mod prices;
#[cfg(test)]
mod tests;

use std::collections::HashMap;
use std::sync::LazyLock;

use pob_build::GameData;
use pob_build::trade::TradeStatus;
use pob_core::Game;
use pob_trade::cheapest_search_body;
use serde::Deserialize;
use serde_json::{Value, json};

pub use self::prices::RelatedPriceSites;
use crate::Sessions;
use crate::assets::item_art::is_same_name;
use crate::database::EntryId;
use crate::poe_ninja::prices::unique_kind;
use crate::views::items::clipboard::game_item::{GameItem, GameItemRarity};

/// The groups of a game, as its file has them.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct GroupFile {
    /// The items that are not a unique item of the game data and not on the currency exchange, with
    /// their type on poe.ninja, or `null` for an item without a price there.
    others: HashMap<String, Option<String>>,
    groups: Vec<GroupEntry>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct GroupEntry {
    title: String,
    /// Groups with the same set open together, with the group of the checked item first.
    set: Option<String>,
    /// The items that open the group.
    items: Vec<String>,
    /// What these items give.
    #[serde(default)]
    leads_to: Vec<ItemEntry>,
}

#[derive(Debug, Deserialize)]
#[serde(untagged)]
enum ItemEntry {
    Name(String),
    Detailed(DetailedEntry),
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct DetailedEntry {
    name: String,
    /// The variant of a unique item on poe.ninja, such as `4 Flasks`.
    variant: Option<String>,
    /// Set for an item whose unidentified copies have a price of their own.
    unidentified: Option<Unidentified>,
}

/// The unidentified copies of an item that the trade site searches for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Unidentified {
    /// Each copy, because the item level does not change the price.
    AnyLevel,
    /// The copies from this item level, which is the lowest one that the boss of the group drops.
    FromLevel(u32),
}

/// Reads a file of this module. A test reads both files, so a file with an error does not ship.
fn read(json: &str) -> GroupFile {
    serde_json::from_str(json).unwrap_or_else(|error| unreachable!("related items: {error}"))
}

fn group_file(game: Game) -> &'static GroupFile {
    static POE1: LazyLock<GroupFile> = LazyLock::new(|| read(include_str!("poe1.json")));
    static POE2: LazyLock<GroupFile> = LazyLock::new(|| read(include_str!("poe2.json")));
    match game {
        Game::Poe1 => &POE1,
        Game::Poe2 => &POE2,
    }
}

/// Items that belong together.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RelatedGroup {
    /// The title, such as the name of the boss.
    pub title: &'static str,
    /// The items that open the group.
    pub items: Vec<RelatedItem>,
    /// What the items of the group give. Empty for a group that only compares its items.
    pub leads_to: Vec<RelatedItem>,
}

/// An item of a group.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RelatedItem {
    /// The name.
    pub name: &'static str,
    /// The variant, such as `4 Flasks`, when the group is about only one of them.
    pub variant: Option<&'static str>,
    /// Whether the item is unique, a gem, or another item.
    pub rarity: GameItemRarity,
    /// The path of the art (under `assets/<game>/`). `None` when the item has no art.
    pub art: Option<String>,
    /// Its entry in the database. `None` when the database does not have it.
    pub entry: Option<EntryId>,
    /// Whether it is the item of the price check.
    pub is_checked: bool,
    /// The unidentified copies with a price of their own. `None` for an item without such a price.
    pub unidentified: Option<Unidentified>,
    source: PriceSource,
}

/// Where an item of a group has its price.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum PriceSource {
    /// The currency exchange in the game.
    Exchange,
    /// The prices of this type on poe.ninja.
    Ninja(&'static str),
    Nowhere,
}

impl RelatedItem {
    /// The search of the trade site for the cheapest unidentified copies.
    #[must_use]
    pub fn unidentified_search(&self, game: Game) -> Option<Value> {
        let mut filters = json!({
            "misc_filters": { "filters": { "identified": { "option": "false" } } },
        });
        if let Unidentified::FromLevel(level) = self.unidentified? {
            let group = match game {
                Game::Poe1 => "misc_filters",
                Game::Poe2 => "type_filters",
            };
            filters[group]["filters"]["ilvl"] = json!({ "min": level });
        }
        let query = json!({
            "status": { "option": TradeStatus::Securable.id() },
            "name": self.name,
            "filters": filters,
        });
        Some(cheapest_search_body(game, &query))
    }
}

/// The name of `item` in the groups: the name of a unique item, and the base type of each other
/// item.
fn group_name(item: &GameItem) -> &str {
    match &item.title {
        Some(title) if item.rarity == GameItemRarity::Unique && !item.is_beast() => {
            title.strip_prefix("Foulborn ").unwrap_or(title)
        }
        _ => &item.base_type,
    }
}

/// The name without the tier of a map, because a group is about the map of each tier.
fn without_tier(name: &str) -> &str {
    name.split_once(" (Tier ").map_or(name, |(map, _)| map)
}

impl Sessions {
    /// The groups that `item` opens, in the order of their file. Empty while the data loads, and
    /// for an item without a group.
    #[must_use]
    pub fn related_items(&self, game: Game, item: &GameItem) -> Vec<RelatedGroup> {
        let loaded = self.game_data();
        let Some(data) = loaded.games().iter().find(|data| data.game == game) else {
            return Vec::new();
        };
        let checked = group_name(item);
        let file = group_file(game);
        let kind = without_tier(checked);
        let opens = |group: &GroupEntry| {
            let mut names = group.items.iter();
            names.any(|name| is_same_name(without_tier(name), kind))
        };
        let (opened, others): (Vec<_>, Vec<_>) = file.groups.iter().partition(|group| opens(group));
        let sets: Vec<&String> = opened
            .iter()
            .filter_map(|group| group.set.as_ref())
            .collect();
        let of_set =
            |group: &&GroupEntry| group.set.as_ref().is_some_and(|set| sets.contains(&set));
        let shown = opened
            .iter()
            .copied()
            .chain(others.into_iter().filter(of_set));
        let related = |entry| self.related_item(data, entry, checked);
        shown
            .map(|group| RelatedGroup {
                title: &group.title,
                items: group
                    .items
                    .iter()
                    .map(|name| related((name, None, None)))
                    .collect(),
                leads_to: group
                    .leads_to
                    .iter()
                    .map(|entry| related(entry.parts()))
                    .collect(),
            })
            .collect()
    }

    fn related_item(
        &self,
        data: &GameData,
        (name, variant, unidentified): EntryParts,
        checked: &str,
    ) -> RelatedItem {
        let game = data.game;
        let mut uniques = data.data.uniques.iter();
        let unique = uniques.find(|unique| is_same_name(&unique.name, name));
        let source = match (group_file(game).others.get(name), unique) {
            (Some(Some(kind)), _) => PriceSource::Ninja(kind),
            (Some(None), _) => PriceSource::Nowhere,
            (None, Some(unique)) => unique_kind(game, &unique.item_type)
                .map_or(PriceSource::Nowhere, PriceSource::Ninja),
            (None, None) => PriceSource::Exchange,
        };
        let rarity = match source {
            PriceSource::Ninja(kind) if kind.starts_with("Unique") => GameItemRarity::Unique,
            _ if data.data.gem_by_name(name).is_some() => GameItemRarity::Gem,
            _ => GameItemRarity::Other,
        };
        RelatedItem {
            name,
            variant,
            rarity,
            art: match source {
                PriceSource::Ninja("Beast") => self.beast_art(game),
                _ => self.named_item_art(game, rarity, name),
            },
            entry: match source {
                PriceSource::Ninja("Beast") => self.monster_entry(data, name).ok().flatten(),
                _ => self.named_entry(data, rarity, name),
            },
            is_checked: is_same_name(name, checked),
            unidentified,
            source,
        }
    }
}

/// The name, the variant, and the unidentified copies.
type EntryParts = (&'static str, Option<&'static str>, Option<Unidentified>);

impl ItemEntry {
    fn parts(&'static self) -> EntryParts {
        match self {
            Self::Name(name) => (name, None, None),
            Self::Detailed(entry) => (&entry.name, entry.variant.as_deref(), entry.unidentified),
        }
    }
}
