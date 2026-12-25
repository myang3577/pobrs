//! `PoE` 2 runes and soul cores, with the rules of upstream `Export/Scripts/soulcores.lua` and
//! `Export/Bases/soulcore.txt` that write `Data/ModRunes.lua`.

use std::collections::{BTreeMap, HashMap};

use pob_core::item::stat_hash::hash_stat_hashes;
use pob_game_files::{DatRow, DatTable, Value};

use crate::assets::game_files::{OpenInstall, read_table};
use crate::extract::descriptions::csd::StatDescriptorTable;
use crate::extract::descriptions::csd_format::{FormatterLookups, StatRange, describe_stats};
use crate::extract::mods::pools::round_order;
use crate::extract::tables::{
    col_bool, col_int, col_key, col_key_list, col_str, col_uint, index_by_key, index_by_str,
};
use crate::game_data::{RuneDef, RuneSlotMods};

/// Trade-hash metadata of one rune slot, matching `tradeHashes` of `Export/Scripts/soulcores.lua`.
pub(in crate::extract) struct RuneTradeSlot {
    pub(in crate::extract) slot: String,
    pub(in crate::extract) has_lines: bool,
    pub(in crate::extract) trade_hashes: BTreeMap<u32, Vec<String>>,
}

/// Extracted runes with their trade-hash metadata by rune name.
pub(in crate::extract) struct ExtractedRunes {
    pub(in crate::extract) runes: Vec<RuneDef>,
    pub(in crate::extract) trade_slots: BTreeMap<String, Vec<RuneTradeSlot>>,
}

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
        // `shield` is for Atziri's Splendour, which counts as a non-parrying shield.
        &["targe", "buckler", "crest shield", "tower shield", "shield"],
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

pub(super) fn extract_with_trade(
    install: &OpenInstall,
    descriptors: &StatDescriptorTable,
    lookups: &FormatterLookups,
) -> Result<ExtractedRunes, String> {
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
    let mut trade_slots = BTreeMap::new();
    for pattern in BASE_MATCHES {
        for row in tables.bases.rows() {
            let id = col_str(row, "Id")?;
            if id.contains(pattern)
                && let Some((rune_def, slots)) = rune(&tables, &index, descriptors, lookups, &id)?
            {
                trade_slots.insert(rune_def.name.clone(), slots);
                runes.push(rune_def);
            }
        }
    }
    Ok(ExtractedRunes { runes, trade_slots })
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
) -> Result<Option<(RuneDef, Vec<RuneTradeSlot>)>, String> {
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
    let (slots, trade_slots) = match index.core_by_base.get(&base.index()) {
        Some(&core) => {
            let stat_rows = index
                .stats_by_core
                .get(&core)
                .map_or(&[][..], Vec::as_slice);
            rune_slots(tables, descriptors, lookups, core, stat_rows)
                .map_err(|err| format!("{name}: {err}"))?
        }
        None => (Vec::new(), Vec::new()),
    };
    let rune = RuneDef {
        name,
        base_id: id.to_owned(),
        slots,
    };
    Ok(Some((rune, trade_slots)))
}

fn rune_slots(
    tables: &Tables,
    descriptors: &StatDescriptorTable,
    lookups: &FormatterLookups,
    core: usize,
    stat_rows: &[usize],
) -> Result<(Vec<RuneSlotMods>, Vec<RuneTradeSlot>), String> {
    let core = tables.cores.row(core).ok_or("missing soul core")?;
    let mut slots: Vec<RuneSlotMods> = Vec::new();
    let mut trade_slots: Vec<RuneTradeSlot> = Vec::new();
    for &index in stat_rows {
        let row = tables
            .core_stats
            .row(index)
            .ok_or("missing soul core stats")?;
        append_core_stat_row(
            tables,
            descriptors,
            lookups,
            core,
            row,
            &mut slots,
            &mut trade_slots,
        )?;
    }
    Ok((slots, trade_slots))
}

fn append_core_stat_row(
    tables: &Tables,
    descriptors: &StatDescriptorTable,
    lookups: &FormatterLookups,
    core: DatRow<'_>,
    row: DatRow<'_>,
    slots: &mut Vec<RuneSlotMods>,
    trade_slots: &mut Vec<RuneTradeSlot>,
) -> Result<(), String> {
    let stats = stat_values(tables, row, "Stats", "StatValue")?;
    let bonded = stat_values(tables, row, "BondedStats", "BondedValues")?;
    if stats.is_empty() && bonded.is_empty() {
        return Ok(());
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
        let row_hashes = row_trade_hashes(tables, row, descriptors, lookups)?;
        // Regular and bonded stats can be separate rows of one slot.
        let pos = if let Some(pos) = slots.iter().position(|slot| slot.slot == slot_type) {
            pos
        } else {
            slots.push(new_slot(tables, core, slot_type)?);
            trade_slots.push(RuneTradeSlot {
                slot: slot_type.to_owned(),
                has_lines: false,
                trade_hashes: BTreeMap::new(),
            });
            slots.len() - 1
        };
        if !desc.lines.is_empty() {
            trade_slots[pos].has_lines = true;
        }
        trade_slots[pos].trade_hashes.extend(row_hashes);
        slots[pos].lines.extend(desc.lines);
        slots[pos]
            .stat_order
            .extend(desc.orders.into_iter().map(round_order));
        slots[pos].bonded.extend(bonded_desc.lines);
        slots[pos]
            .bonded_stat_order
            .extend(bonded_desc.orders.into_iter().map(round_order));
    }
    Ok(())
}

/// Computes `tradeHashes` for one `SoulCoreStats` row matching `Export/Scripts/soulcores.lua`.
fn row_trade_hashes(
    tables: &Tables,
    row: DatRow<'_>,
    descriptors: &StatDescriptorTable,
    lookups: &FormatterLookups,
) -> Result<BTreeMap<u32, Vec<String>>, String> {
    let stat_keys = col_key_list(row, "Stats")?;
    let stat_vals = match row.get("StatValue").map_err(|err| err.to_string())? {
        Value::List(values) => values,
        other => return Err(format!("StatValue holds {other:?}, not a list")),
    };
    let mut out = BTreeMap::new();
    let mut idx = 0;
    while idx < stat_keys.len() {
        let stat = tables
            .stats
            .row(stat_keys[idx])
            .ok_or("Stats references a missing row")?;
        let id = col_str(stat, "Id")?;
        let mut hashes = vec![col_uint(stat, "Hash")?];
        let val = stat_int(&stat_vals, idx)?;
        let mut current = HashMap::from([(id.clone(), StatRange { min: val, max: val })]);
        if id.contains("minimum")
            && let Some(&next_key) = stat_keys.get(idx + 1)
        {
            let next = tables
                .stats
                .row(next_key)
                .ok_or("Stats references a missing row")?;
            let next_id = col_str(next, "Id")?;
            if next_id.contains("maximum") {
                idx += 1;
                hashes.push(col_uint(next, "Hash")?);
                let next_val = stat_int(&stat_vals, idx)?;
                current.insert(
                    next_id,
                    StatRange {
                        min: next_val,
                        max: next_val,
                    },
                );
            }
        }
        let desc = describe_stats(descriptors, &current, lookups);
        out.insert(hash_stat_hashes(&hashes), desc.lines);
        idx += 1;
    }
    Ok(out)
}

fn stat_int(values: &[Value], index: usize) -> Result<f64, String> {
    match values.get(index) {
        Some(Value::Int(value)) => Ok(f64::from(*value)),
        other => Err(format!("StatValue {index} holds {other:?}")),
    }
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
