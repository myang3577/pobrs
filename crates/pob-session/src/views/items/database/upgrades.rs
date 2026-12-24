//! The items that can replace the item of a slot: the items of the build, the shared items, and
//! the item databases in one list, and the texts of their changes.

use std::cmp::Ordering;

use pob_build::trade::TradeSlot;
use pob_core::Game;
use pob_format::localize_number;

use super::{CatalogItem, DatabaseKind, catalog_item_matches_slot, sort_name};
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
}

impl UpgradeOrigin {
    /// The place of the origin in the list: the items that the player has come first.
    #[must_use]
    pub const fn rank(self) -> u8 {
        match self {
            Self::Build(_) => 0,
            Self::Shared(_) => 1,
            Self::Database(DatabaseKind::Unique) => 2,
            Self::Database(DatabaseKind::Rare) => 3,
            Self::Database(DatabaseKind::Viscera) => 4,
        }
    }

    /// The origin after the base of an item, for example `in this build`.
    #[must_use]
    pub const fn text(self) -> &'static str {
        match self {
            Self::Build(_) => "in this build",
            Self::Shared(_) => "shared item",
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
}

impl UpgradeSource {
    /// The choices of `game`, in the order of the page.
    #[must_use]
    pub const fn for_game(game: Game) -> &'static [Self] {
        match game {
            Game::Poe1 => &[
                Self::All,
                Self::Build,
                Self::Database(DatabaseKind::Unique),
                Self::Database(DatabaseKind::Rare),
                Self::Database(DatabaseKind::Viscera),
                Self::Shared,
            ],
            Game::Poe2 => &[
                Self::All,
                Self::Build,
                Self::Database(DatabaseKind::Unique),
                Self::Database(DatabaseKind::Rare),
                Self::Shared,
            ],
        }
    }

    /// Label of the choice.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::All => "All",
            Self::Build => "In this build",
            Self::Database(DatabaseKind::Unique) => "Uniques",
            Self::Database(DatabaseKind::Rare) => "Rare templates",
            Self::Database(DatabaseKind::Viscera) => "Viscera",
            Self::Shared => "Shared",
        }
    }

    /// Whether the choice shows the items of `origin`.
    #[must_use]
    pub fn shows(self, origin: UpgradeOrigin) -> bool {
        match (self, origin) {
            (Self::All, _)
            | (Self::Build, UpgradeOrigin::Build(_))
            | (Self::Shared, UpgradeOrigin::Shared(_)) => true,
            (Self::Database(shown), UpgradeOrigin::Database(kind)) => shown == kind,
            _ => false,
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
}

impl UpgradeItem {
    /// An item of a database.
    #[must_use]
    pub const fn of_database(kind: DatabaseKind, item: CatalogItem) -> Self {
        Self {
            origin: UpgradeOrigin::Database(kind),
            item,
            slots: None,
        }
    }

    /// An item of the build.
    #[must_use]
    pub fn of_build(view: &BuildItemView) -> Self {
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
        let mut item = catalog_item(&shared.raw);
        if let Some(same) = known
            .into_iter()
            .find(|known| known.base_name == item.base_name)
        {
            item.item_type.clone_from(&same.item_type);
            item.weapon_type.clone_from(&same.weapon_type);
            item.base_id.clone_from(&same.base_id);
        }
        item.default_slot = slots.first().cloned();
        Self {
            origin: UpgradeOrigin::Shared(shared.id),
            item,
            slots: Some(slots.to_vec()),
        }
    }

    /// Whether `place` of a build of `game` takes the item. A jewel can still need a larger
    /// socket, and an off-hand item another weapon, which only the calculation tells.
    #[must_use]
    pub fn fits(&self, game: Game, place: &TradeSlot) -> bool {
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
                    None => catalog_item_matches_slot(game, slot, &self.item),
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

/// The database form of item text, without what only the game data has.
fn catalog_item(raw: &str) -> CatalogItem {
    let display = ItemDisplay::parse(raw, None);
    CatalogItem {
        base_name: display.base_type.unwrap_or_else(|| display.name.clone()),
        name: display.name,
        base_id: None,
        item_type: String::new(),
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

/// The text of `change` of a stat that was `before`: in percent, or the difference when the stat
/// was zero.
#[must_use]
pub fn change_text(before: f64, change: f64) -> String {
    let (value, decimals, unit) = if before == 0.0 {
        (change, 0, "")
    } else {
        (change / before.abs() * 100.0, 1, "%")
    };
    let text = localize_number(&format!("{:.decimals$}", value.abs()));
    if text.chars().all(|ch| matches!(ch, '0' | '.' | ',')) {
        return format!("0{unit}");
    }
    let sign = if value < 0.0 { '−' } else { '+' };
    format!("{sign}{text}{unit}")
}
