//! The trade search of items like one item: its unique name, or its category and base, its item
//! level, its defences, and its mods, each with a lowest and a highest value (the Buy Similar
//! popup of `CompareBuySimilar.lua`).

use pob_build::trade::{TradeItemCategory, TradeStatus};
use pob_core::Game;
use pob_core::item::card::{CardLineKind, CardSection, ItemCard};
use serde_json::{Map, Value, json};

use super::matching::{StatIndex, stat_types};
use crate::views::items::card::{ItemDisplay, ItemRarity};
use crate::views::items::clipboard::game_item::GameItemModKind;

/// The kind of a mod for the trade site.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SimilarKind {
    /// Enchantments, also anoints.
    Enchant,
    /// Implicit mods.
    Implicit,
    /// Explicit, crafted, and fractured mods.
    Explicit,
}

/// A mod of the item, or the sum of its mods of one trade stat.
#[derive(Debug, Clone, PartialEq)]
pub struct SimilarMod {
    /// Kind of the mod.
    pub kind: SimilarKind,
    /// The mod lines.
    pub lines: Vec<String>,
    /// IDs of the trade stats. Empty when the trade site has none for the mod, and more than one
    /// when the text is ambiguous.
    pub ids: Vec<String>,
    /// The value of the mod.
    pub value: Option<f64>,
    /// The trade stat has the opposite word, such as `increased` for `reduced`.
    pub invert: bool,
    /// The exact value of the trade stat, such as the seed of a timeless jewel. Such a mod has no
    /// range.
    pub option: Option<Value>,
}

impl SimilarMod {
    /// Whether the trade site has a stat for the mod.
    #[must_use]
    pub const fn searchable(&self) -> bool {
        !self.ids.is_empty()
    }

    /// Whether the search takes a lowest and a highest value for the mod.
    #[must_use]
    pub const fn has_range(&self) -> bool {
        self.option.is_none() && self.value.is_some()
    }
}

/// A defence of the item, such as its armour.
#[derive(Debug, Clone, PartialEq)]
pub struct SimilarDefence {
    /// Name of the defence.
    pub label: String,
    /// Key of the defence filter of the trade site.
    pub trade_key: &'static str,
    /// The value of the item.
    pub value: f64,
}

/// What a search of similar items looks for.
#[derive(Debug, Clone, PartialEq)]
pub struct SimilarItem {
    /// The game of the item.
    pub game: Game,
    /// The name of the item.
    pub title: String,
    /// The name of a unique item that the search finds by name.
    pub unique: Option<String>,
    /// Whether the unique item is Foulborn.
    pub foulborn: bool,
    /// The base type. `None` if the game data does not know the base of the item.
    pub base_type: Option<String>,
    /// The trade category, for an item that is not unique.
    pub category: Option<TradeItemCategory>,
    /// The defences, for armour that is not unique.
    pub defences: Vec<SimilarDefence>,
    /// The mods.
    pub mods: Vec<SimilarMod>,
}

/// A filter with a lowest and a highest value.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct SimilarRange {
    /// Whether the search uses the filter.
    pub on: bool,
    /// The lowest value.
    pub min: Option<f64>,
    /// The highest value.
    pub max: Option<f64>,
}

/// The choices of a search of similar items.
#[derive(Debug, Clone, PartialEq)]
pub struct SimilarChoices {
    /// How the sellers trade.
    pub status: TradeStatus,
    /// Whether the search finds only the base type of the item.
    pub base_type: bool,
    /// The item level. The search uses it when it has a value.
    pub item_level: SimilarRange,
    /// One filter for each defence.
    pub defences: Vec<SimilarRange>,
    /// One filter for each mod.
    pub mods: Vec<SimilarRange>,
}

/// Defence properties of the card and their trade keys.
const DEFENCES: [(&str, &str); 5] = [
    ("Armour", "ar"),
    ("Evasion Rating", "ev"),
    ("Energy Shield", "es"),
    ("Ward", "ward"),
    ("Runic Ward", "ward"),
];

/// The number of a property value such as `1,200`.
fn property_number(value: &str) -> Option<f64> {
    let digits: String = value.chars().filter(char::is_ascii_digit).collect();
    digits.parse().ok()
}

/// The name of a unique item for the trade site: without `Foulborn` and a number at the end,
/// and only when the unique list has it (`buildURL`). The longest known name wins.
fn unique_name(title: &str, uniques: &[String]) -> Option<String> {
    let name = title.trim().trim_start_matches("Foulborn ").trim();
    let name = name
        .rsplit_once(' ')
        .filter(|(_, last)| last.chars().all(|c| c.is_ascii_digit()))
        .map_or(name, |(rest, _)| rest)
        .to_lowercase();
    uniques
        .iter()
        .filter(|unique| name.contains(&unique.to_lowercase()))
        .max_by_key(|unique| unique.len())
        .cloned()
}

/// The kind of a card line, for the user and for the trade site. `None` for a line that the search
/// leaves out, such as a rune.
const fn kind_of(
    section: CardSection,
    kind: CardLineKind,
) -> Option<(SimilarKind, GameItemModKind)> {
    Some(match (section, kind) {
        (_, CardLineKind::Rune) => return None,
        (CardSection::Enchant, _) => (SimilarKind::Enchant, GameItemModKind::Enchant),
        (CardSection::Implicit, _) => (SimilarKind::Implicit, GameItemModKind::Implicit),
        (CardSection::Explicit, CardLineKind::Crafted) => {
            (SimilarKind::Explicit, GameItemModKind::Crafted)
        }
        (CardSection::Explicit, CardLineKind::Fractured) => {
            (SimilarKind::Explicit, GameItemModKind::Fractured)
        }
        (CardSection::Explicit, _) => (SimilarKind::Explicit, GameItemModKind::Explicit),
    })
}

/// The mods of `card`. Mods of one kind and one trade stat sum up, as the trade site sums them,
/// but not stats with an exact value (`addModEntries`).
fn similar_mods(game: Game, card: &ItemCard, index: &StatIndex) -> Vec<SimilarMod> {
    let mut mods: Vec<SimilarMod> = Vec::new();
    for line in card.lines.iter().filter(|line| !line.disabled) {
        let Some((kind, mod_kind)) = kind_of(line.section, line.kind) else {
            continue;
        };
        let text = line.text.replace('\n', " ");
        let found = index.find(stat_types(game, mod_kind), &text);
        let entry = SimilarMod {
            kind,
            lines: vec![text],
            ids: found
                .as_ref()
                .map_or_else(Vec::new, |found| found.ids.clone()),
            value: found.as_ref().and_then(|found| found.value),
            invert: found.as_ref().is_some_and(|found| found.invert),
            option: found.and_then(|found| found.option),
        };
        let same = mods.iter_mut().find(|known| {
            entry.searchable()
                && entry.option.is_none()
                && known.option.is_none()
                && known.kind == entry.kind
                && known.ids == entry.ids
        });
        match same {
            Some(known) => {
                if let Some(value) = entry.value {
                    let value = if known.invert == entry.invert {
                        value
                    } else {
                        -value
                    };
                    known.value = Some(known.value.unwrap_or(0.0) + value);
                }
                known.lines.extend(entry.lines);
            }
            None => mods.push(entry),
        }
    }
    mods
}

/// `{ min, max }` of a range, with the sign of the trade stat. `None` without a value.
pub(super) fn range_value(min: Option<f64>, max: Option<f64>, invert: bool) -> Option<Value> {
    let (min, max) = if invert {
        (max.map(|max| -max), min.map(|min| -min))
    } else {
        (min, max)
    };
    let mut value = Map::new();
    if let Some(min) = min {
        value.insert("min".to_owned(), number(min));
    }
    if let Some(max) = max {
        value.insert("max".to_owned(), number(max));
    }
    (!value.is_empty()).then_some(Value::Object(value))
}

/// `value` as the trade site takes it. The site refuses `6.0` for a filter that counts, such as the
/// linked sockets.
#[expect(
    clippy::cast_possible_truncation,
    reason = "a filter value is much smaller than the largest whole number"
)]
fn number(value: f64) -> Value {
    if value.fract() == 0.0 {
        json!(value as i64)
    } else {
        json!(value)
    }
}

/// The stat groups of a query for `mods`, which has the filters of the trade stats of each mod.
pub(super) fn stat_groups(mods: impl IntoIterator<Item = Vec<Value>>) -> Vec<Value> {
    let mut and = Vec::new();
    let mut groups = Vec::new();
    for filters in mods {
        if filters.len() == 1 {
            and.extend(filters);
        } else {
            // An ambiguous text matches any of its stats.
            groups.push(json!({ "type": "count", "value": { "min": 1 }, "filters": filters }));
        }
    }
    let mut stats = vec![json!({ "type": "and", "filters": and })];
    stats.extend(groups);
    stats
}

impl SimilarItem {
    /// The search of items like the item `raw` with the computed `card`. `uniques` has the
    /// names of the unique items of the game.
    #[must_use]
    pub(super) fn new(
        game: Game,
        raw: &str,
        card: &ItemCard,
        category: Option<TradeItemCategory>,
        uniques: &[String],
        index: &StatIndex,
    ) -> Self {
        let display = ItemDisplay::parse(raw, None);
        let is_unique = display.rarity == ItemRarity::Unique;
        let base_type = category
            .as_ref()
            .map(|category| category.base.clone())
            .or_else(|| display.base_type.clone());
        let defences = if is_unique {
            Vec::new()
        } else {
            DEFENCES
                .iter()
                .filter_map(|(label, trade_key)| {
                    let property = card.properties.iter().find(|p| p.label == *label)?;
                    Some(SimilarDefence {
                        label: (*label).to_owned(),
                        trade_key,
                        value: property_number(&property.value)?,
                    })
                })
                .collect()
        };
        Self {
            game,
            unique: is_unique
                .then(|| unique_name(&display.name, uniques))
                .flatten(),
            foulborn: is_unique && display.name.starts_with("Foulborn "),
            title: display.name,
            base_type,
            category: category.filter(|_| !is_unique),
            defences,
            mods: similar_mods(game, card, index),
        }
    }

    /// Whether the search finds the item by its unique name.
    #[must_use]
    pub const fn is_unique(&self) -> bool {
        self.unique.is_some()
    }

    /// The first choices: no filter on, the value of each defence and mod as its lowest value.
    #[must_use]
    pub fn choices(&self) -> SimilarChoices {
        let lowest = |value: Option<f64>| SimilarRange {
            on: false,
            min: value.filter(|value| *value != 0.0),
            max: None,
        };
        SimilarChoices {
            status: TradeStatus::Available,
            base_type: false,
            item_level: SimilarRange::default(),
            defences: self
                .defences
                .iter()
                .map(|defence| lowest(Some(defence.value.floor())))
                .collect(),
            mods: self.mods.iter().map(|entry| lowest(entry.value)).collect(),
        }
    }

    /// The filter of the trade stat `id` of `entry`.
    fn stat_filter(entry: &SimilarMod, range: &SimilarRange, id: &str) -> Value {
        let mut filter = json!({ "id": id });
        let value = entry.option.clone().or_else(|| {
            range_value(range.min, range.max, entry.invert).filter(|_| entry.has_range())
        });
        if let Some(value) = value {
            filter["value"] = value;
        }
        filter
    }

    /// The query of the trade site for `choices`.
    #[must_use]
    pub fn query(&self, choices: &SimilarChoices) -> Value {
        let on = self.mods.iter().zip(&choices.mods);
        let stats = stat_groups(
            on.filter(|(entry, range)| range.on && entry.searchable())
                .map(|(entry, range)| {
                    let ids = entry.ids.iter();
                    ids.map(|id| Self::stat_filter(entry, range, id)).collect()
                }),
        );
        let mut query = json!({ "status": { "option": choices.status.id() }, "stats": stats });
        let mut filters = Map::new();
        if let Some(name) = &self.unique {
            query["name"] = json!(name);
            if let Some(base) = &self.base_type {
                query["type"] = json!(base);
            }
            if self.foulborn {
                filters.insert(
                    "misc_filters".to_owned(),
                    json!({ "filters": { "foulborn_item": { "option": "true" } } }),
                );
            }
        } else {
            self.insert_item_filters(choices, &mut query, &mut filters);
        }
        if !filters.is_empty() {
            query["filters"] = Value::Object(filters);
        }
        query
    }

    /// The category, base, item level, and defence filters of an item that is not unique.
    fn insert_item_filters(
        &self,
        choices: &SimilarChoices,
        query: &mut Value,
        filters: &mut Map<String, Value>,
    ) {
        let mut type_filters = Map::new();
        if let Some(category) = &self.category {
            type_filters.insert("category".to_owned(), json!({ "option": category.query }));
        }
        if choices.base_type
            && let Some(base) = &self.base_type
        {
            query["type"] = json!(base);
        }
        if let Some(level) = range_value(choices.item_level.min, choices.item_level.max, false) {
            match self.game {
                Game::Poe1 => {
                    let level = json!({ "filters": { "ilvl": level } });
                    filters.insert("misc_filters".to_owned(), level);
                }
                Game::Poe2 => {
                    type_filters.insert("ilvl".to_owned(), level);
                }
            }
        }
        if !type_filters.is_empty() {
            filters.insert(
                "type_filters".to_owned(),
                json!({ "filters": type_filters }),
            );
        }
        let defences: Map<String, Value> = self
            .defences
            .iter()
            .zip(&choices.defences)
            .filter(|(_, range)| range.on)
            .filter_map(|(defence, range)| {
                Some((
                    defence.trade_key.to_owned(),
                    range_value(range.min, range.max, false)?,
                ))
            })
            .collect();
        if !defences.is_empty() {
            let key = match self.game {
                Game::Poe1 => "armour_filters",
                Game::Poe2 => "equipment_filters",
            };
            filters.insert(key.to_owned(), json!({ "filters": defences }));
        }
    }
}
