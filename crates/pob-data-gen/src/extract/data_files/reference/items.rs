//! Currency and fragments: the base items that change an item or an area.

use std::collections::{BTreeMap, HashMap, HashSet};

use pob_core::Game;
use pob_game_files::{DatRow, DatTable};

use super::super::ModText;
use super::kinds::{SCARABS, untraded_kind};
use super::lines;
use crate::assets::game_files::{OpenInstall, read_table};
use crate::extract::tables::{col_int, col_key, col_key_list, col_str, index_by_key};
use crate::reference::{ReferenceCategory, ReferenceEntry, ReferenceFact};

/// The item classes that the two categories have.
const CLASSES: &[&str] = &[
    "AtlasCurrency",
    "AtlasUpgradeItem",
    "Breachstone",
    "BrequelFruit",
    "Currency",
    "DelveSocketableCurrency",
    "DelveStackableSocketableCurrency",
    "Expedition2Logbooks",
    "ExpeditionLogbook",
    "Incubator",
    "IncubatorStackable",
    "Leaguestone",
    "MapFragment",
    "MemoryLine",
    "MiscMapItem",
    "Omen",
    "PinnacleKeyStackable",
    "StackableCurrency",
    "TowerAugmentation",
    "UltimatumKey",
    "UncutReservationGemStackable",
    "UncutSkillGemStackable",
    "UncutSupportGemStackable",
    "UniqueFragment",
    "VaultKey",
];

/// The start of the IDs of stand-ins for an action of the game, which are not items, and of items
/// that another category of the page has.
const SKIPPED: &[&str] = &[
    "Metadata/Items/Currency/AncestralTattoo",
    "Metadata/Items/Currency/CurrencyIncursionCorrupt",
    "Metadata/Items/Currency/CurrencyItemisedProphecy",
    "Metadata/Items/Currency/CurrencyLabyrinthEnchant",
    "Metadata/Items/Currency/Runegraft",
    "Metadata/Items/MicrotransactionCurrency/",
];

/// The categories of the exchange whose items are one kind, although the exchange splits them.
const WHOLE: &[&str] = &["Essences", "Legion", "UncutGems"];

/// The classes of the items that open or change an area.
const FRAGMENT_CLASSES: &[&str] = &[
    "AtlasCurrency",
    "Breachstone",
    "Expedition2Logbooks",
    "MapFragment",
];

/// The categories of the exchange that other categories of the page have.
const ELSEWHERE: &[&str] = &["DivinationCards", "Runegrafts", "Tattoos"];

/// The place of an item on the currency exchange.
struct Exchange {
    /// The position in the list of the exchange.
    order: usize,
    category: Name,
    sub_category: Name,
    /// The fee in gold.
    fee: i32,
}

/// A row of `CurrencyExchangeCategories`.
struct Name {
    id: String,
    name: String,
}

impl Exchange {
    /// The category and the kind of the item on the page.
    fn kind(&self, name: &str, class: &str) -> (ReferenceCategory, &str) {
        let (category, sub) = (&self.category, &self.sub_category);
        let is_fragment = matches!(category.id.as_str(), "Fragments" | "Legion")
            || sub.id.starts_with("Fragments")
            || name.contains("Splinter")
            || FRAGMENT_CLASSES.contains(&class);
        let kind = if WHOLE.contains(&category.id.as_str()) || sub.id == "Currency" {
            &category.name
        } else {
            &sub.name
        };
        let category = if is_fragment {
            ReferenceCategory::Fragments
        } else {
            ReferenceCategory::Currency
        };
        (category, kind)
    }
}

struct Tables<'a> {
    game: Game,
    mods: &'a ModText,
    bases: DatTable,
    classes: DatTable,
    flavour: DatTable,
    currency: DatTable,
    /// The `CurrencyItems` row of each base item.
    currency_rows: HashMap<usize, usize>,
    exchange: HashMap<usize, Exchange>,
}

/// An entry with its place in the list.
pub(super) struct Placed {
    pub(super) entry: ReferenceEntry,
    pub(super) category: ReferenceCategory,
    /// The position on the exchange. `None` for an item that the exchange does not have.
    pub(super) order: Option<usize>,
}

/// The currency and the fragments of the game of `install`.
pub(super) fn extract(
    install: &OpenInstall,
    mods: &ModText,
) -> Result<BTreeMap<ReferenceCategory, Vec<ReferenceEntry>>, String> {
    let currency = read_table(install, "CurrencyItems")?;
    let tables = Tables {
        game: install.game,
        mods,
        bases: read_table(install, "BaseItemTypes")?,
        classes: read_table(install, "ItemClasses")?,
        flavour: read_table(install, "FlavourText")?,
        currency_rows: index_by_key(&currency, "BaseItemType")?,
        currency,
        exchange: exchange(install)?,
    };
    let mut placed = Vec::new();
    for base in tables.bases.rows() {
        placed.extend(tables.place(base)?);
    }
    Ok(in_order(placed))
}

/// The entries of each category. The kinds of the exchange come first, in its order.
pub(super) fn in_order(
    mut placed: Vec<Placed>,
) -> BTreeMap<ReferenceCategory, Vec<ReferenceEntry>> {
    // An old form of an item can have the name of the current one.
    placed.sort_by_key(|item| item.order.unwrap_or(usize::MAX));
    let mut names = HashSet::new();
    placed.retain(|item| names.insert(item.entry.name.clone()) || item.order.is_some());
    let mut first = HashMap::new();
    for (index, item) in placed.iter().enumerate() {
        let is_legacy = item.entry.kind == SCARABS;
        let _ = first
            .entry((item.category, item.entry.kind.clone()))
            .or_insert((is_legacy, index));
    }
    placed.sort_by_key(|item| {
        first
            .get(&(item.category, item.entry.kind.clone()))
            .copied()
    });
    let mut entries: BTreeMap<_, Vec<_>> = BTreeMap::new();
    for item in placed {
        entries.entry(item.category).or_default().push(item.entry);
    }
    entries
}

impl Tables<'_> {
    /// The entry of `base`. `None` for an item that the page does not show as a reference.
    fn place(&self, base: DatRow<'_>) -> Result<Option<Placed>, String> {
        let (id, name) = (col_str(base, "Id")?, col_str(base, "Name")?);
        let class = match col_key(base, "ItemClass")?.and_then(|key| self.classes.row(key)) {
            Some(class) => col_str(class, "Id")?,
            None => return Ok(None),
        };
        if name.trim().is_empty()
            || name.contains("DNT")
            || name.contains('[')
            || !CLASSES.contains(&class.as_str())
            || SKIPPED.iter().any(|start| id.starts_with(start))
        {
            return Ok(None);
        }
        let exchange = self.exchange.get(&base.index());
        let (category, kind) = match exchange {
            Some(exchange) if ELSEWHERE.contains(&exchange.category.id.as_str()) => {
                return Ok(None);
            }
            Some(exchange) => exchange.kind(&name, &class),
            None => match untraded_kind(self.game, &id, &class) {
                Some(known) => known,
                None => return Ok(None),
            },
        };
        Ok(Some(Placed {
            entry: ReferenceEntry {
                text: self.text(base)?,
                facts: self.facts(base, exchange)?,
                tables: Vec::new(),
                name: name.trim().to_owned(),
                kind: kind.to_owned(),
                id,
            },
            category,
            order: exchange.map(|exchange| exchange.order),
        }))
    }

    /// What the item does, how the player uses it, and its flavour text.
    fn text(&self, base: DatRow<'_>) -> Result<Vec<Vec<String>>, String> {
        let mut text = Vec::new();
        if let Some(currency) = self.currency_of(base) {
            text.push(lines(&col_str(currency, "Description")?));
            text.push(lines(&col_str(currency, "Directions")?));
        }
        for row in col_key_list(base, "ImplicitMods")? {
            text.push(lines(&self.mods.describe(self.game, row)?.lines.join("\n")));
        }
        if let Some(flavour) =
            col_key(base, "FlavourTextKey")?.and_then(|key| self.flavour.row(key))
        {
            text.push(lines(&col_str(flavour, "Text")?));
        }
        text.retain(|lines| !lines.is_empty());
        Ok(text)
    }

    fn facts(
        &self,
        base: DatRow<'_>,
        exchange: Option<&Exchange>,
    ) -> Result<Vec<ReferenceFact>, String> {
        let stack = match self.currency_of(base) {
            Some(currency) => col_int(currency, "StackSize")?,
            None => 0,
        };
        let fee = exchange.map_or(0, |exchange| exchange.fee);
        let facts = [("Stack size", stack, 1), ("Exchange fee in gold", fee, 0)];
        let known = facts.into_iter().filter(|(_, value, usual)| value > usual);
        Ok(known
            .map(|(label, value, _)| ReferenceFact {
                label: label.to_owned(),
                value: value.to_string(),
            })
            .collect())
    }

    fn currency_of(&self, base: DatRow<'_>) -> Option<DatRow<'_>> {
        let row = self.currency_rows.get(&base.index())?;
        self.currency.row(*row)
    }
}

/// The items of the currency exchange, by base item row.
fn exchange(install: &OpenInstall) -> Result<HashMap<usize, Exchange>, String> {
    let (item, fee) = match install.game {
        Game::Poe1 => ("BaseItemType", "GoldFee"),
        Game::Poe2 => ("Item", "GoldPurchaseFee"),
    };
    let categories = read_table(install, "CurrencyExchangeCategories")?;
    let name = |row: DatRow<'_>, column| -> Result<Name, String> {
        let category = col_key(row, column)?
            .and_then(|key| categories.row(key))
            .ok_or_else(|| format!("CurrencyExchange row {} has no {column}", row.index()))?;
        Ok(Name {
            id: col_str(category, "Id")?,
            name: col_str(category, "Name")?,
        })
    };
    let mut items = HashMap::new();
    for row in read_table(install, "CurrencyExchange")?.rows() {
        if let Some(base) = col_key(row, item)? {
            let place = Exchange {
                order: row.index(),
                category: name(row, "Category")?,
                sub_category: name(row, "SubCategory")?,
                fee: col_int(row, fee)?,
            };
            let _ = items.insert(base, place);
        }
    }
    Ok(items)
}
