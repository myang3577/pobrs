//! The base items that are reference entries: currency, fragments, divination cards, and maps.

use std::collections::{BTreeMap, HashMap};

use pob_core::Game;
use pob_game_files::{DatRow, DatTable};

use super::super::ModText;
use super::kinds::{DISABLED_CARDS, LEGACY, OTHER_CARDS, RELIQUARY_KEYS, VAULT_KEY, untraded_kind};
use super::maps::{self, NAMED_MAPS, NamedMaps};
use super::{Entries, fact, lines};
use crate::assets::game_files::{OpenInstall, read_table};
use crate::extract::tables::{col_bool, col_int, col_key, col_key_list, col_str, index_by_key};
use crate::reference::{ReferenceArt, ReferenceCategory, ReferenceEntry, ReferenceFact};

/// The item classes of currency and fragments.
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
    "ItemisedSanctum",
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
/// that another category of the page has. The items of the exchange are always real.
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
const ELSEWHERE: &[&str] = &["Runegrafts", "Tattoos"];

const DIVINATION_CARD: &str = "DivinationCard";
/// The name of a category of divination cards on the exchange starts with this.
const CARDS: &str = "Divination Cards ";

/// The place of an item on the currency exchange.
struct Exchange {
    /// The position in the list of the exchange.
    order: usize,
    category: Name,
    sub_category: Name,
    /// The fee in gold. `None` when the exchange does not trade the item in the current league.
    fee: Option<i32>,
}

/// A row of `CurrencyExchangeCategories`.
struct Name {
    id: String,
    name: String,
}

impl Exchange {
    /// The category and the kind of the item on the page.
    fn kind(&self, name: &str, class: &str) -> (ReferenceCategory, &str) {
        if class == VAULT_KEY {
            return (ReferenceCategory::Fragments, RELIQUARY_KEYS);
        }
        let (category, sub) = (&self.category, &self.sub_category);
        let is_fragment = category.id == "Fragments"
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
    /// The picture of each divination card.
    cards: HashMap<usize, String>,
    named_maps: Option<NamedMaps>,
}

/// An entry with its place in the list.
pub(super) struct Placed {
    pub(super) entry: ReferenceEntry,
    pub(super) category: ReferenceCategory,
    /// The position on the exchange. `None` for an item that the exchange does not have.
    pub(super) order: Option<usize>,
    pub(super) form: Form,
}

/// Tells the current form of an item, the greatest one, from old forms with the same name.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord)]
pub(super) struct Form {
    /// The exchange trades it in the current league.
    pub(super) is_traded: bool,
    pub(super) is_on_exchange: bool,
    /// Old forms do not stack, or have no currency data.
    pub(super) stack_size: i32,
    /// The version of a map.
    pub(super) version: i32,
}

/// The base items of `install` that are reference entries, and the unique maps.
pub(super) fn extract(install: &OpenInstall, mods: &ModText) -> Result<Entries, String> {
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
        cards: card_art(install)?,
        named_maps: NamedMaps::load(install)?,
    };
    let mut placed = Vec::new();
    for base in tables.bases.rows() {
        placed.extend(tables.place(base)?);
    }
    let unique_maps = maps::unique_maps(install)?.into_iter();
    placed.extend(unique_maps.map(|entry| Placed {
        entry,
        category: ReferenceCategory::Maps,
        order: None,
        form: Form::default(),
    }));
    Ok(in_order(placed))
}

/// The entries of each category. The kinds of the exchange come first, in its order.
pub(super) fn in_order(mut placed: Vec<Placed>) -> Entries {
    placed.sort_by_key(|item| item.order.unwrap_or(usize::MAX));
    let mut current: HashMap<String, Form> = HashMap::new();
    for item in &placed {
        let best = current.entry(item.entry.name.clone()).or_default();
        *best = item.form.max(*best);
    }
    // Two forms can be equal, so the first one removes the name.
    placed.retain(|item| {
        let is_current = current.get(&item.entry.name) == Some(&item.form);
        is_current && current.remove(&item.entry.name).is_some()
    });
    let mut first = HashMap::new();
    for (index, item) in placed.iter().enumerate() {
        let is_legacy = item.entry.kind.ends_with(LEGACY);
        let _ = first
            .entry((item.category, item.entry.kind.clone()))
            .or_insert((is_legacy, index));
    }
    placed.sort_by_key(|item| {
        let kind = first.get(&(item.category, item.entry.kind.clone()));
        // The tables have the maps with a name in the order of the versions of the Atlas.
        let name = (item.entry.kind == NAMED_MAPS).then(|| item.entry.name.clone());
        (kind.copied(), name)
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
        if name.trim().is_empty() || name.contains("DNT") || name.contains('[') {
            return Ok(None);
        }
        let exchange = self.exchange.get(&base.index());
        let text = self.text(base)?;
        let map = maps::kind(self.game, &id, &class);
        let (category, kind) = match exchange {
            _ if class == DIVINATION_CARD && self.game == Game::Poe1 => {
                let kind = match text.first() {
                    Some(reward) if reward == &["Disabled"] => DISABLED_CARDS,
                    _ => card_kind(exchange),
                };
                (ReferenceCategory::DivinationCards, kind)
            }
            _ if let Some(kind) = map => (ReferenceCategory::Maps, kind),
            _ if !CLASSES.contains(&class.as_str()) => return Ok(None),
            Some(exchange) if ELSEWHERE.contains(&exchange.category.id.as_str()) => {
                return Ok(None);
            }
            Some(exchange) => exchange.kind(&name, &class),
            None if SKIPPED.iter().any(|start| id.starts_with(start)) => return Ok(None),
            None => match untraded_kind(self.game, &id, &class) {
                Some(known) => known,
                None => return Ok(None),
            },
        };
        Ok(Some(Placed {
            entry: ReferenceEntry {
                text,
                facts: self.facts(base, exchange)?,
                tables: Vec::new(),
                art: self
                    .cards
                    .get(&base.index())
                    .cloned()
                    .map(ReferenceArt::File),
                name: name.trim().to_owned(),
                kind: kind.to_owned(),
                id,
            },
            category,
            order: exchange.map(|exchange| exchange.order),
            form: Form {
                is_traded: exchange.is_some_and(|exchange| exchange.fee.is_some()),
                is_on_exchange: exchange.is_some(),
                stack_size: self.stack_size(base)?,
                version: match &self.named_maps {
                    Some(maps) if kind == NAMED_MAPS => maps.version(base.index())?,
                    // A map with a tier replaces a map with a name.
                    _ => i32::MAX,
                },
            },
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
        let stack = self.stack_size(base)?;
        let fee = exchange.and_then(|exchange| exchange.fee).unwrap_or(0);
        let facts = [("Stack size", stack, 1), ("Exchange fee in gold", fee, 0)];
        let known = facts.into_iter().filter(|(_, value, usual)| value > usual);
        let known = known.map(|(label, value, _)| fact(label, &value.to_string()));
        let map = self.named_maps.as_ref();
        let map = map.map_or_else(|| Ok(Vec::new()), |maps| maps.facts(base.index()))?;
        Ok(known.chain(map).collect())
    }

    /// The stack size, or 0 for an item without currency data.
    fn stack_size(&self, base: DatRow<'_>) -> Result<i32, String> {
        self.currency_of(base)
            .map_or(Ok(0), |currency| col_int(currency, "StackSize"))
    }

    fn currency_of(&self, base: DatRow<'_>) -> Option<DatRow<'_>> {
        let row = self.currency_rows.get(&base.index())?;
        self.currency.row(*row)
    }
}

/// What the card gives, in the words of the exchange.
fn card_kind(exchange: Option<&Exchange>) -> &str {
    exchange.map_or(OTHER_CARDS, |exchange| {
        let name = exchange.sub_category.name.as_str();
        name.strip_prefix(CARDS).unwrap_or(name)
    })
}

/// The texture of each divination card, by base item row.
fn card_art(install: &OpenInstall) -> Result<HashMap<usize, String>, String> {
    let mut art = HashMap::new();
    if install.game == Game::Poe1 {
        for row in read_table(install, "DivinationCardArt")?.rows() {
            if let Some(base) = col_key(row, "BaseItemTypesKey")? {
                let _ = art.insert(base, col_str(row, "VirtualFile")?);
            }
        }
    }
    Ok(art)
}

/// The items of the currency exchange, by base item row.
fn exchange(install: &OpenInstall) -> Result<HashMap<usize, Exchange>, String> {
    let (item, fee, enabled) = match install.game {
        Game::Poe1 => ("BaseItemType", "GoldFee", "EnabledInLeague"),
        Game::Poe2 => ("Item", "GoldPurchaseFee", "EnabledInChallengeLeague"),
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
                fee: if col_bool(row, enabled)? {
                    Some(col_int(row, fee)?)
                } else {
                    None
                },
            };
            let _ = items.insert(base, place);
        }
    }
    Ok(items)
}
