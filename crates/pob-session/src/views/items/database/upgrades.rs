//! The items that can replace the item of a slot: the items of the build, the shared items, the
//! item databases, and the results of the trade search in one list, and the texts of their changes.

use std::cmp::Ordering;

use pob_build::trade::{TradeItemBase, TradeSlot};
use pob_core::Game;
use pob_format::localize_number;

use super::{CatalogItem, DatabaseKind, SlotRules, catalog_item_matches_slot, sort_name};
use crate::library::SharedItemView;
use crate::views::items::BuildItemView;
use crate::views::items::card::{ItemDisplay, ItemRarity, item_rarity};
use crate::views::items::slots::parse_gear_socket_slot;

/// The stat of the damage column.
pub const DAMAGE_STAT: &str = "FullDPS";
/// The stat of the hit pool column.
pub const HIT_POOL_STAT: &str = "TotalEHP";

/// Where an item of the list is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum UpgradeOrigin {
    /// An item of the build, by ID.
    Build(u32),
    /// A shared item, by ID.
    Shared(u32),
    /// An item of a database.
    Database(DatabaseKind),
    /// A result of the trade search.
    Trade,
}

impl UpgradeOrigin {
    /// The place of the origin in the list: the items that the player has come first.
    #[must_use]
    pub const fn rank(self) -> u8 {
        match self {
            Self::Build(_) => 0,
            Self::Shared(_) => 1,
            Self::Trade => 2,
            Self::Database(DatabaseKind::Unique) => 3,
            Self::Database(DatabaseKind::Rare) => 4,
            Self::Database(DatabaseKind::Viscera) => 5,
        }
    }

    /// The origin after the base of an item, for example `in this build`.
    #[must_use]
    pub const fn text(self) -> &'static str {
        match self {
            Self::Build(_) => "in this build",
            Self::Shared(_) => "shared item",
            Self::Trade => "trade",
            Self::Database(DatabaseKind::Unique) => "unique",
            Self::Database(DatabaseKind::Rare) => "rare template",
            Self::Database(DatabaseKind::Viscera) => "viscera",
        }
    }
}

/// The items that the list shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum UpgradeSource {
    /// Every item.
    #[default]
    All,
    /// The items of the build.
    Build,
    /// The items of a database.
    Database(DatabaseKind),
    /// The shared items.
    Shared,
    /// The results of the trade search.
    Trade,
}

impl UpgradeSource {
    /// The choices of the page, in its order. The shared items and the viscera have no choice of
    /// their own: [`Self::All`] shows them.
    pub const CHOICES: [Self; 5] = [
        Self::All,
        Self::Build,
        Self::Database(DatabaseKind::Unique),
        Self::Database(DatabaseKind::Rare),
        Self::Trade,
    ];

    /// The lists that [`Self::All`] shows for a build of `game`.
    #[must_use]
    pub const fn lists(game: Game) -> &'static [Self] {
        match game {
            Game::Poe1 => &[
                Self::Build,
                Self::Shared,
                Self::Trade,
                Self::Database(DatabaseKind::Unique),
                Self::Database(DatabaseKind::Rare),
                Self::Database(DatabaseKind::Viscera),
            ],
            Game::Poe2 => &[
                Self::Build,
                Self::Shared,
                Self::Trade,
                Self::Database(DatabaseKind::Unique),
                Self::Database(DatabaseKind::Rare),
            ],
        }
    }

    /// The name of the source.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::All => "All sources",
            Self::Build => "In this build",
            Self::Database(DatabaseKind::Unique) => "Uniques",
            Self::Database(DatabaseKind::Rare) => "Rare templates",
            Self::Database(DatabaseKind::Viscera) => "Viscera",
            Self::Shared => "Shared items",
            Self::Trade => "Trade",
        }
    }
}

/// An item of the list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UpgradeItem {
    /// Where the item is.
    pub origin: UpgradeOrigin,
    /// The item, as in a database.
    pub item: CatalogItem,
    /// The slots of the build that take the item. `None` for a database item, whose item type
    /// tells its slots.
    pub slots: Option<Vec<String>>,
    /// Where the build uses its item, or the price of a trade result.
    pub note: Option<String>,
}

impl UpgradeItem {
    /// An item of a database.
    #[must_use]
    pub const fn of_database(kind: DatabaseKind, item: CatalogItem) -> Self {
        Self {
            origin: UpgradeOrigin::Database(kind),
            item,
            slots: None,
            note: None,
        }
    }

    /// An item of the build, which uses it at `usage`.
    #[must_use]
    pub fn of_build(view: &BuildItemView, usage: String) -> Self {
        let mut item = catalog_item(&view.raw);
        item.base_name.clone_from(&view.craft_state.base_name);
        item.base_id.clone_from(&view.base_id);
        item.base_lines.clone_from(&view.craft_state.base_lines);
        item.item_type = view.item_type.clone().unwrap_or_default();
        item.weapon_type.clone_from(&view.weapon_type);
        item.default_slot = view.compatible_slots.first().cloned();
        Self {
            origin: UpgradeOrigin::Build(view.id),
            item,
            slots: Some(view.compatible_slots.clone()),
            note: Some(usage),
        }
    }

    /// A shared item that `slots` of the build take. An item of `known` with the same base gives
    /// its item type.
    #[must_use]
    pub fn of_shared<'a>(
        shared: &SharedItemView,
        slots: &[String],
        known: impl IntoIterator<Item = &'a CatalogItem>,
    ) -> Self {
        let mut item = item_with_known_base(&shared.raw, known);
        item.default_slot = slots.first().cloned();
        Self {
            origin: UpgradeOrigin::Shared(shared.id),
            item,
            slots: Some(slots.to_vec()),
            note: None,
        }
    }

    /// The item `raw` of `base` that the trade search found for `place`, with its price.
    #[must_use]
    pub fn of_trade(raw: &str, base: &TradeItemBase, price: String, place: &TradeSlot) -> Self {
        let item = CatalogItem {
            base_name: base.name.clone(),
            base_id: base.base_id.clone(),
            item_type: base.item_type.clone(),
            default_slot: base.default_slot.clone(),
            weapon_type: base.weapon_type.clone(),
            ..catalog_item(raw)
        };
        let slots: Vec<String> = match place {
            TradeSlot::Slot(slot) => vec![slot.clone()],
            TradeSlot::Socket(_) => Vec::new(),
        };
        Self {
            origin: UpgradeOrigin::Trade,
            item,
            slots: Some(slots),
            note: Some(price),
        }
    }

    /// The text after the base of the item: where it is, and its note.
    #[must_use]
    pub fn origin_text(&self) -> String {
        let origin = self.origin.text();
        match &self.note {
            Some(note) if matches!(self.origin, UpgradeOrigin::Build(_)) => note.clone(),
            Some(note) => format!("{origin}, {note}"),
            None => origin.to_owned(),
        }
    }

    /// Whether `place` of a build with `rules` takes the item. A jewel can still need a larger
    /// socket, and an off-hand item another weapon, which only the calculation tells.
    #[must_use]
    pub fn fits(&self, rules: SlotRules, place: &TradeSlot) -> bool {
        match place {
            TradeSlot::Socket(_) if matches!(self.origin, UpgradeOrigin::Database(_)) => {
                self.item.item_type == "Jewel"
            }
            TradeSlot::Socket(_) => pob_build::is_jewel_text(&self.item.raw),
            TradeSlot::Slot(slot) => match &self.slots {
                Some(slots) => slots.contains(slot),
                None => match parse_gear_socket_slot(slot) {
                    Some(socket) if socket.abyssal => self.item.base_name.ends_with("Eye Jewel"),
                    Some(_) => {
                        self.item.item_type == "Jewel"
                            && item_rarity(&self.item.raw) != ItemRarity::Unique
                    }
                    None => catalog_item_matches_slot(rules, slot, &self.item),
                },
            },
        }
    }
}

/// The place of an item in the sorted list.
#[derive(Debug, Clone, PartialEq)]
pub struct UpgradeOrder {
    change: f64,
    rank: u8,
    name: String,
}

impl UpgradeOrder {
    /// The place of `item` by its name.
    #[must_use]
    pub fn by_name(item: &UpgradeItem) -> Self {
        Self {
            change: 0.0,
            rank: 0,
            name: sort_name(&item.item),
        }
    }

    /// The place of `item` by `change` of the sort stat. An item without a change comes last, and
    /// equal changes put the items that the player has first.
    #[must_use]
    pub fn by_change(item: &UpgradeItem, change: Option<f64>) -> Self {
        Self {
            change: change.unwrap_or(f64::NEG_INFINITY),
            rank: item.origin.rank(),
            name: sort_name(&item.item),
        }
    }

    /// Compares 2 places, the best one first.
    #[must_use]
    pub fn compare(&self, other: &Self) -> Ordering {
        other
            .change
            .total_cmp(&self.change)
            .then_with(|| self.rank.cmp(&other.rank))
            .then_with(|| self.name.cmp(&other.name))
    }
}

/// The database form of item text, with the item type of the item of `known` that has its base.
fn item_with_known_base<'a>(
    raw: &str,
    known: impl IntoIterator<Item = &'a CatalogItem>,
) -> CatalogItem {
    let mut item = catalog_item(raw);
    if let Some(same) = known
        .into_iter()
        .find(|known| known.base_name == item.base_name)
    {
        item.item_type.clone_from(&same.item_type);
        item.sub_type.clone_from(&same.sub_type);
        item.weapon_type.clone_from(&same.weapon_type);
        item.base_id.clone_from(&same.base_id);
    }
    item
}

/// The database form of item text, without what only the game data has.
fn catalog_item(raw: &str) -> CatalogItem {
    let display = ItemDisplay::parse(raw, None);
    CatalogItem {
        base_name: display.base_type.unwrap_or_else(|| display.name.clone()),
        name: display.name,
        base_id: None,
        item_type: String::new(),
        sub_type: None,
        raw: raw.to_owned(),
        league: None,
        source: None,
        req_level: 0,
        req_str: 0,
        req_dex: 0,
        req_int: 0,
        base_lines: Vec::new(),
        default_slot: None,
        weapon_type: None,
    }
}

/// `value` as a whole number, or from 100,000 as three digits with a unit, for example `2.78M`.
fn short_number(value: f64) -> String {
    // The limits are where the rounded number gets another digit.
    let units = [(1e9, "B"), (1e6, "M"), (1e3, "K")];
    let unit = units
        .into_iter()
        .find(|(size, _)| value >= 99_999.5 && value >= size * 0.9995);
    let Some((size, unit)) = unit else {
        return localize_number(&format!("{value:.0}"));
    };
    let scaled = value / size;
    let decimals = if scaled >= 99.95 {
        0
    } else if scaled >= 9.995 {
        1
    } else {
        2
    };
    localize_number(&format!("{scaled:.decimals$}")) + unit
}

/// The text of `change` of a stat that was `before`: in percent, or the difference when the stat
/// was zero.
#[must_use]
pub fn change_text(before: f64, change: f64) -> String {
    let (value, text, unit) = if before == 0.0 {
        (change, short_number(change.abs()), "")
    } else {
        let percent = change / before.abs() * 100.0;
        let text = localize_number(&format!("{:.1}", percent.abs()));
        (percent, text, "%")
    };
    if text.chars().all(|ch| matches!(ch, '0' | '.' | ',')) {
        return format!("0{unit}");
    }
    let sign = if value < 0.0 { '−' } else { '+' };
    format!("{sign}{text}{unit}")
}
