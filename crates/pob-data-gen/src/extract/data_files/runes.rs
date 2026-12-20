//! `PoE` 2 runes and soul cores, with the rules of upstream `Export/Scripts/soulcores.lua` and
//! `Export/Bases/soulcore.txt` that write `Data/ModRunes.lua`.

use std::collections::HashMap;

use pob_game_files::{DatRow, DatTable, Value};

use crate::assets::game_files::{OpenInstall, read_table};
use crate::extract::descriptions::csd::StatDescriptorTable;
use crate::extract::descriptions::csd_format::{FormatterLookups, StatRange, describe_stats};
use crate::extract::mods::pools::round_order;
use crate::extract::tables::{
    col_bool, col_int, col_key, col_key_list, col_str, index_by_key, index_by_str,
};
use crate::game_data::{RuneDef, RuneSlotMods};

/// The `#baseMatch` patterns of `soulcore.txt`, in order. They hold no Lua pattern characters.
const BASE_MATCHES: [&str; 12] = [
    "Metadata/Items/SoulCores/SoulCore",
    "Metadata/Items/SoulCores/Thesis",
    "Metadata/Items/SoulCores/AmanamusGaze",
    "Metadata/Items/SoulCores/KurgalsGaze",
    "Metadata/Items/SoulCores/TecrodsGaze",
    "Metadata/Items/SoulCores/UlamansGaze",
    "Metadata/Items/SoulCores/Rune",
    "Metadata/Items/SoulCores/Emergent",
    "Metadata/Items/SoulCores/Talisman",
    "Metadata/Items/SoulCores/Idol",
    "Metadata/Items/SoulCores/Carved",
    "Metadata/Items/SoulCores/AugmentAnoint",
];

/// The item types of each `SoulCoreStatCategories` ID. Another category is its lowercase ID.
const SLOT_TYPES: [(&str, &[&str]); 14] = [
    ("All", &["weapon", "armour", "caster"]),
    ("Martial Weapon", &["weapon"]),
    ("Caster Weapon", &["caster"]),
    ("Wand or Staff", &["wand", "staff"]),
    ("Armour", &["armour"]),
    ("Buckler or Targe", &["buckler", "targe"]),
    ("Non-parrying Shields", &["tower shield", "crest shield"]),
    ("Martial Or Caster Weapon", &["weapon", "caster"]),
    ("Martial Weapon Wand or Staff", &["weapon", "wand", "staff"]),
    ("Quarterstaff or Spear", &["quarterstaff", "spear"]),
    (
        "Shield",
        &["targe", "buckler", "crest shield", "tower shield"],
    ),
    (
        "Maces or Talisman",
        &["one hand mace", "two hand mace", "talisman"],
    ),
    ("Crossbow Bow or Spear", &["crossbow", "bow", "spear"]),
    (
        "One Hand Mace or Quarterstaff",
        &["one hand mace", "quarterstaff"],
    ),
];

const DEFAULT_LIMIT: &str = "GenericLimit1";

struct Tables {
    bases: DatTable,
    cores: DatTable,
    core_stats: DatTable,
    categories: DatTable,
    types: DatTable,
    limits: DatTable,
    stats: DatTable,
}

pub(super) fn extract(
    install: &OpenInstall,
    descriptors: &StatDescriptorTable,
    lookups: &FormatterLookups,
) -> Result<Vec<RuneDef>, String> {
    let table = |name| read_table(install, name);
    let tables = Tables {
        bases: table("BaseItemTypes")?,
        cores: table("SoulCores")?,
        core_stats: table("SoulCoreStats")?,
        categories: table("SoulCoreStatCategories")?,
        types: table("SoulCoreTypes")?,
        limits: table("SoulCoreLimits")?,
        stats: table("Stats")?,
    };
    let index = Index::new(&tables)?;
    let mut runes = Vec::new();
    for pattern in BASE_MATCHES {
        for row in tables.bases.rows() {
            let id = col_str(row, "Id")?;
            if id.contains(pattern) {
                runes.extend(rune(&tables, &index, descriptors, lookups, &id)?);
            }
        }
    }
    Ok(runes)
}

/// Row lookups that upstream does with `GetRow` and `GetRowList`.
struct Index {
    core_by_base: HashMap<usize, usize>,
    stats_by_core: HashMap<usize, Vec<usize>>,
    first_base_by_id: HashMap<String, usize>,
}

impl Index {
    fn new(tables: &Tables) -> Result<Self, String> {
        let mut stats_by_core: HashMap<usize, Vec<usize>> = HashMap::new();
        for row in tables.core_stats.rows() {
            if let Some(core) = col_key(row, "Id")? {
                stats_by_core.entry(core).or_default().push(row.index());
            }
        }
        Ok(Self {
            core_by_base: index_by_key(&tables.cores, "BaseItemTypes")?,
            stats_by_core,
            first_base_by_id: index_by_str(&tables.bases, "Id")?,
        })
    }
}

/// The rune of upstream's `#base <id>` directive, or `None` for an unfinished (`DNT`) item.
fn rune(
    tables: &Tables,
    index: &Index,
    descriptors: &StatDescriptorTable,
    lookups: &FormatterLookups,
    id: &str,
) -> Result<Option<RuneDef>, String> {
    let base = tables
        .bases
        .row(index.first_base_by_id[id])
        .ok_or("missing base")?;
    let name = col_str(base, "Name")?;
    if name.contains("DNT") {
        return Ok(None);
    }
    let name = name
        .replace('ö', "o")
        .trim_matches(|ch: char| ch.is_ascii_whitespace() || ch == '\u{b}')
        .to_owned();
    let slots = match index.core_by_base.get(&base.index()) {
        Some(&core) => {
            let stat_rows = index
                .stats_by_core
                .get(&core)
                .map_or(&[][..], Vec::as_slice);
            rune_slots(tables, descriptors, lookups, core, stat_rows)
                .map_err(|err| format!("{name}: {err}"))?
        }
        None => Vec::new(),
    };
    Ok(Some(RuneDef { name, slots }))
}

fn rune_slots(
    tables: &Tables,
    descriptors: &StatDescriptorTable,
    lookups: &FormatterLookups,
    core: usize,
    stat_rows: &[usize],
) -> Result<Vec<RuneSlotMods>, String> {
    let core = tables.cores.row(core).ok_or("missing soul core")?;
    let mut slots: Vec<RuneSlotMods> = Vec::new();
    for &index in stat_rows {
        let row = tables
            .core_stats
            .row(index)
            .ok_or("missing soul core stats")?;
        let stats = stat_values(tables, row, "Stats", "StatValue")?;
        let bonded = stat_values(tables, row, "BondedStats", "BondedValues")?;
        if stats.is_empty() && bonded.is_empty() {
            continue;
        }
        let category = linked_id(row, "Category", &tables.categories)?;
        let lowercase = [category.to_lowercase()];
        let slot_types: Vec<&str> = match SLOT_TYPES.iter().find(|(id, _)| *id == category) {
            Some((_, types)) => types.to_vec(),
            None => lowercase.iter().map(String::as_str).collect(),
        };
        for slot_type in slot_types {
            let desc = describe_stats(descriptors, &stats, lookups);
            let bonded_desc = describe_stats(descriptors, &bonded, lookups);
            if desc.orders.is_empty() && bonded_desc.orders.is_empty() {
                continue;
            }
            // Regular and bonded stats can be separate rows of one slot.
            if !slots.iter().any(|slot| slot.slot == slot_type) {
                slots.push(new_slot(tables, core, slot_type)?);
            }
            let slot = slots
                .iter_mut()
                .find(|slot| slot.slot == slot_type)
                .ok_or("missing slot")?;
            slot.lines.extend(desc.lines);
            slot.stat_order
                .extend(desc.orders.into_iter().map(round_order));
            slot.bonded.extend(bonded_desc.lines);
            slot.bonded_stat_order
                .extend(bonded_desc.orders.into_iter().map(round_order));
        }
    }
    Ok(slots)
}

fn new_slot(tables: &Tables, core: DatRow<'_>, slot_type: &str) -> Result<RuneSlotMods, String> {
    let limit = col_key(core, "Limit")?
        .map(|key| {
            tables
                .limits
                .row(key)
                .ok_or("Limit references a missing row")
        })
        .transpose()?;
    let limit_id = limit.map(|row| col_str(row, "Id")).transpose()?;
    Ok(RuneSlotMods {
        slot: slot_type.to_owned(),
        kind: linked_id(core, "Type", &tables.types)?,
        lines: Vec::new(),
        stat_order: Vec::new(),
        bonded: Vec::new(),
        bonded_stat_order: Vec::new(),
        can_socket_in_unique_items: col_bool(core, "CanSocketInUniqueItems")?,
        can_socket_in_jewelry: col_bool(core, "CanSocketInJewellery")?,
        can_socket_in_chakra_slots: col_bool(core, "CanSocketInChakraSlots")?,
        req_level: u32::try_from(col_int(core, "LevelReq")?)
            .map_err(|err| format!("LevelReq: {err}"))?,
        limit: limit
            .map(|row| col_int(row, "Limit"))
            .transpose()?
            .map(|value| u32::try_from(value).map_err(|err| format!("Limit: {err}")))
            .transpose()?,
        limit_id: limit_id.filter(|id| id != DEFAULT_LIMIT),
    })
}

fn linked_id(row: DatRow<'_>, column: &str, table: &DatTable) -> Result<String, String> {
    let linked = col_key(row, column)?
        .and_then(|key| table.row(key))
        .ok_or_else(|| format!("{column} references no row"))?;
    col_str(linked, "Id")
}

/// The fixed value of each stat of a stat and value list pair. A later stat replaces an earlier
/// one with the same ID.
fn stat_values(
    tables: &Tables,
    row: DatRow<'_>,
    stats_column: &str,
    values_column: &str,
) -> Result<HashMap<String, StatRange>, String> {
    let values = match row.get(values_column).map_err(|err| err.to_string())? {
        Value::List(values) => values,
        other => return Err(format!("{values_column} holds {other:?}, not a list")),
    };
    let mut stats = HashMap::new();
    for (index, key) in col_key_list(row, stats_column)?.into_iter().enumerate() {
        let stat = tables
            .stats
            .row(key)
            .ok_or("Stats references a missing row")?;
        let value = match values.get(index) {
            Some(Value::Int(value)) => f64::from(*value),
            other => return Err(format!("{values_column} {index} holds {other:?}")),
        };
        stats.insert(
            col_str(stat, "Id")?,
            StatRange {
                min: value,
                max: value,
            },
        );
    }
    Ok(stats)
}
