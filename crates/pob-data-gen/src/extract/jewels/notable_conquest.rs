//! Extracts the input of the `PoE` 2 notable conquests (`Export/Scripts/legionPassives.lua`,
//! `legionLookUpTables.lua` and the `jewelSlots` of `passivetree.lua`).

use std::collections::BTreeMap;

use pob_core::Game;
use pob_game_files::{DatRow, DatTable, GameFiles, SpecSchema};

use crate::extract::descriptions::csd_format::StatRange;
use crate::extract::tables::{
    col_bool, col_int, col_int_list, col_key, col_key_list, col_str, col_uint, read_table,
};
use crate::game_data::{
    LegionNodeDef, NotableConquest, OverrideInput, OverrideNotable, PoolNotable,
};

/// `PassiveType` of a notable in `AlternatePassiveSkills`.
const NOTABLE: i32 = 3;

/// `Id` prefix of the notables of the desecrated timeless jewel lines in `PassiveSkills`.
const OVERRIDE_PREFIX: &str = "AbyssJewelHistoricOverrideNotable";

/// Reads the conquest input. `describe` gives the passive of an id, name and stat values.
pub(super) fn extract_notable_conquest(
    files: &GameFiles,
    schema: &SpecSchema,
    [alternates, stats]: [&DatTable; 2],
    describe: impl Fn(String, String, Vec<(String, u32, StatRange)>) -> LegionNodeDef,
) -> Result<NotableConquest, String> {
    let passives = read_table(files, schema, Game::Poe2, "PassiveSkills")?;
    let slots = read_table(files, schema, Game::Poe2, "PassiveJewelSlots")?;
    let mut conquest = NotableConquest {
        pools: extract_pools(alternates)?,
        ..NotableConquest::default()
    };
    for row in passives.rows() {
        let id = col_str(row, "Id")?;
        let hash = col_uint(row, "PassiveSkillNodeId")?;
        if id.starts_with(OVERRIDE_PREFIX) {
            let passive = describe(id, col_str(row, "Name")?, passive_stats(row, stats)?);
            conquest.overrides.push(OverrideNotable { hash, passive });
        } else if is_tree_notable(row, &id)? {
            conquest.override_inputs.insert(hash, override_input(row)?);
        }
    }
    for slot in slots.rows() {
        let passive = col_key(slot, "Passive")?
            .and_then(|key| passives.row(key))
            .ok_or_else(|| format!("PassiveJewelSlots row {} has no passive", slot.index()))?;
        conquest
            .jewel_slots
            .push(col_uint(passive, "PassiveSkillNodeId")?);
    }
    for (what, count) in [
        ("notable pool", conquest.pools.len()),
        ("override notable", conquest.overrides.len()),
        ("tree notable", conquest.override_inputs.len()),
        ("jewel slot", conquest.jewel_slots.len()),
    ] {
        if count == 0 {
            return Err(format!("no {what} extracted for the PoE 2 timeless jewels"));
        }
    }
    Ok(conquest)
}

/// The notables with a spawn weight by jewel type.
fn extract_pools(alternates: &DatTable) -> Result<BTreeMap<u8, Vec<PoolNotable>>, String> {
    let mut pools: BTreeMap<u8, Vec<PoolNotable>> = BTreeMap::new();
    for row in alternates.rows() {
        let weight = col_int(row, "SpawnWeight")?;
        if weight <= 0 || !col_int_list(row, "PassiveType")?.contains(&NOTABLE) {
            continue;
        }
        let id = col_str(row, "Id")?;
        let version = col_key(row, "AlternateTreeVersionsKey")?
            .and_then(|version| u8::try_from(version).ok())
            .ok_or_else(|| format!("{id} has no valid alternate tree version"))?;
        let weight = weight.unsigned_abs();
        pools
            .entry(version)
            .or_default()
            .push(PoolNotable { id, weight });
    }
    Ok(pools)
}

/// Whether an override can replace the passive: a notable of the character tree without an
/// ascendancy.
fn is_tree_notable(row: DatRow<'_>, id: &str) -> Result<bool, String> {
    Ok(col_bool(row, "Notable")?
        && !col_bool(row, "JewelSocket")?
        && col_key_list(row, "ClassStart")?.is_empty()
        && col_key(row, "Ascendancy")?.is_none()
        && !id.starts_with("Atlas")
        && !id.starts_with("BrequelTree"))
}

fn override_input(row: DatRow<'_>) -> Result<OverrideInput, String> {
    Ok(OverrideInput {
        stat_count: u32::try_from(col_key_list(row, "Stats")?.len())
            .map_err(|err| format!("too many stats: {err}"))?,
        stat2: col_int(row, "Stat2")?,
        stat3: col_int(row, "Stat3")?,
        stat5: col_int(row, "Stat5")?,
    })
}

/// The stat ids of a tree passive with their position and value.
fn passive_stats(
    row: DatRow<'_>,
    stats: &DatTable,
) -> Result<Vec<(String, u32, StatRange)>, String> {
    let mut values = Vec::new();
    for (key, position) in col_key_list(row, "Stats")?.into_iter().zip(1_u32..) {
        let stat = stats
            .row(key)
            .ok_or_else(|| format!("PassiveSkills names missing stat {key}"))?;
        let value = f64::from(col_int(row, &format!("Stat{position}"))?);
        let range = StatRange {
            min: value,
            max: value,
        };
        values.push((col_str(stat, "Id")?, position, range));
    }
    Ok(values)
}
