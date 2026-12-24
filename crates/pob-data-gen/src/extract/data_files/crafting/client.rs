//! Client table lookups that the crafting extractors share.

use std::collections::{BTreeMap, BTreeSet};

use pob_core::Game;
use pob_game_files::{DatRow, DatTable, GameFiles, SpecSchema};

use crate::extract::tables::{col_bool, col_key, col_str, read_table, read_table_prefix};

/// `ItemClasses.Id` of the equipment and jewels of both games.
const CRAFTED_CLASSES: [&str; 36] = [
    "AbyssJewel",
    "Amulet",
    "Belt",
    "Body Armour",
    "Boots",
    "Bow",
    "Buckler",
    "Claw",
    "CrestShield",
    "Crossbow",
    "Dagger",
    "Flail",
    "Focus",
    "Gloves",
    "Helmet",
    "Jewel",
    "One Hand Axe",
    "One Hand Mace",
    "One Hand Sword",
    "Quiver",
    "Ring",
    "Rune Dagger",
    "Sceptre",
    "Shield",
    "Spear",
    "Staff",
    "Talisman",
    "Targe",
    "Thrusting One Hand Sword",
    "TowerShield",
    "TrapTool",
    "Two Hand Axe",
    "Two Hand Mace",
    "Two Hand Sword",
    "Wand",
    "Warstaff",
];

/// The tables of one game client.
pub(super) struct Client<'a> {
    pub(super) files: &'a GameFiles,
    pub(super) schema: &'a SpecSchema,
    pub(super) game: Game,
}

impl Client<'_> {
    pub(super) fn table(&self, name: &str) -> Result<DatTable, String> {
        read_table(self.files, self.schema, self.game, name)
    }

    /// The table `name` with the first `columns` columns of its layout only.
    pub(super) fn table_prefix(&self, name: &str, columns: usize) -> Result<DatTable, String> {
        read_table_prefix(self.files, self.schema, self.game, name, columns)
    }
}

/// The row that a key of the table `name` refers to.
pub(super) fn row<'t>(table: &'t DatTable, key: usize, name: &str) -> Result<DatRow<'t>, String> {
    table
        .row(key)
        .ok_or_else(|| format!("a key refers to the missing row {key} of {name}"))
}

/// The `Id` of the row that a key of the table `name` refers to.
pub(super) fn id(table: &DatTable, key: usize, name: &str) -> Result<String, String> {
    col_str(row(table, key, name)?, "Id")
}

/// The `Id` of each row that `keys` of the table `name` refer to.
pub(super) fn ids(table: &DatTable, keys: &[usize], name: &str) -> Result<Vec<String>, String> {
    keys.iter().map(|&key| id(table, key, name)).collect()
}

/// A base item that a currency table refers to.
pub(super) struct Item {
    /// `BaseItemTypes` row index.
    pub(super) key: usize,
    pub(super) id: String,
    pub(super) name: String,
}

/// The base items and item classes.
pub(super) struct Items {
    bases: DatTable,
    classes: DatTable,
    /// Base items that the currency exchange trades in the current league.
    traded: BTreeSet<usize>,
}

impl Items {
    pub(super) fn load(client: &Client<'_>) -> Result<Self, String> {
        let (base, enabled) = match client.game {
            Game::Poe1 => ("BaseItemType", "EnabledInLeague"),
            Game::Poe2 => ("Item", "EnabledInChallengeLeague"),
        };
        let mut traded = BTreeSet::new();
        for row in client.table("CurrencyExchange")?.rows() {
            if col_bool(row, enabled)? {
                traded.extend(col_key(row, base)?);
            }
        }
        Ok(Self {
            bases: client.table("BaseItemTypes")?,
            classes: client.table("ItemClasses")?,
            traded,
        })
    }

    pub(super) fn item(&self, key: usize) -> Result<Item, String> {
        let base = row(&self.bases, key, "BaseItemTypes")?;
        Ok(Item {
            key,
            id: col_str(base, "Id")?,
            name: col_str(base, "Name")?,
        })
    }

    /// The base item of the `BaseItemType` column of `row`.
    pub(super) fn of_row(&self, row: DatRow<'_>) -> Result<Item, String> {
        let key = col_key(row, "BaseItemType")?
            .ok_or_else(|| format!("row {} has no base item", row.index()))?;
        self.item(key)
    }

    /// The base item of `row` if the currency exchange trades it. The client marks no currency as
    /// disabled, but its exchange leaves out the items that are not in the game.
    pub(super) fn traded(&self, row: DatRow<'_>) -> Result<Option<Item>, String> {
        let item = self.of_row(row)?;
        Ok(self.is_traded(&item).then_some(item))
    }

    pub(super) fn is_traded(&self, item: &Item) -> bool {
        self.traded.contains(&item.key)
    }

    /// The names of the classes of equipment and jewels in `keys`, sorted.
    pub(super) fn crafted_class_names(
        &self,
        keys: impl IntoIterator<Item = usize>,
    ) -> Result<Vec<String>, String> {
        let mut names = BTreeSet::new();
        for key in keys {
            let class = row(&self.classes, key, "ItemClasses")?;
            if CRAFTED_CLASSES.contains(&col_str(class, "Id")?.as_str()) {
                names.insert(col_str(class, "Name")?);
            }
        }
        Ok(names.into_iter().collect())
    }

    /// The rows of the classes of equipment and jewels.
    pub(super) fn crafted_classes(&self) -> Result<Vec<DatRow<'_>>, String> {
        let mut rows = Vec::new();
        for class in self.classes.rows() {
            if CRAFTED_CLASSES.contains(&col_str(class, "Id")?.as_str()) {
                rows.push(class);
            }
        }
        Ok(rows)
    }

    /// Pairs the `BaseItemTypes.Id` of each cost item with its count.
    pub(super) fn cost(
        &self,
        items: &[usize],
        counts: &[i32],
    ) -> Result<Vec<(String, u32)>, String> {
        if items.len() != counts.len() {
            return Err(format!(
                "a cost has {} items and {} counts",
                items.len(),
                counts.len()
            ));
        }
        items
            .iter()
            .zip(counts)
            .map(|(&key, &count)| Ok((self.item(key)?.id, to_u32(count)?)))
            .collect()
    }
}

/// The `CurrencyItems` text columns by base item key.
pub(super) struct Currency {
    pub(super) action: String,
    pub(super) description: String,
}

pub(super) fn currencies(client: &Client<'_>) -> Result<BTreeMap<usize, Currency>, String> {
    let mut currencies = BTreeMap::new();
    for row in client.table("CurrencyItems")?.rows() {
        if let Some(key) = col_key(row, "BaseItemType")? {
            let currency = Currency {
                action: col_str(row, "Action")?,
                description: super::plain_text(&col_str(row, "Description")?),
            };
            currencies.insert(key, currency);
        }
    }
    Ok(currencies)
}

pub(super) fn to_u32(value: i32) -> Result<u32, String> {
    u32::try_from(value).map_err(|_| format!("{value} is negative"))
}

pub(super) fn to_u16(value: i32) -> Result<u16, String> {
    u16::try_from(value).map_err(|_| format!("{value} is not a level"))
}
