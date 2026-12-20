//! Reads `AlternatePassiveSkills` and `AlternatePassiveAdditions` from a local game install.

use pob_game_files::{DatRow, Value};

use super::alternates::{AlternateAddition, AlternatePassive, AlternateTables, StatRange};
use crate::assets::game_files::{OpenInstall, key, read_table, text};

fn cell(row: DatRow<'_>, column: &str) -> Result<Value, String> {
    row.get(column).map_err(|err| err.to_string())
}

fn int(row: DatRow<'_>, column: &str) -> Result<i32, String> {
    match cell(row, column)? {
        Value::Int(value) => Ok(value),
        other => Err(format!("column {column} holds {other:?}, not an Int")),
    }
}

/// An `Int` cell that is a weight or a count.
fn unsigned(row: DatRow<'_>, column: &str) -> Result<u32, String> {
    let value = int(row, column)?;
    u32::try_from(value).map_err(|_| format!("column {column} holds {value}"))
}

fn range(row: DatRow<'_>, column: &str) -> Result<StatRange, String> {
    match cell(row, column)? {
        Value::Interval(min, max) => Ok(StatRange { min, max }),
        other => Err(format!("column {column} holds {other:?}, not an Interval")),
    }
}

fn int_list(row: DatRow<'_>, column: &str) -> Result<Vec<i32>, String> {
    let Value::List(values) = cell(row, column)? else {
        return Err(format!("column {column} is not a list"));
    };
    values
        .into_iter()
        .map(|value| match value {
            Value::Int(value) => Ok(value),
            other => Err(format!("column {column} holds {other:?}, not an Int")),
        })
        .collect()
}

fn list_len(row: DatRow<'_>, column: &str) -> Result<usize, String> {
    match cell(row, column)? {
        Value::List(values) => Ok(values.len()),
        other => Err(format!("column {column} holds {other:?}, not a list")),
    }
}

/// The row of `AlternateTreeVersions` of a row: the jewel type.
fn jewel_type(row: DatRow<'_>) -> Result<u32, String> {
    let version = key(row, "AlternateTreeVersionsKey")?
        .ok_or_else(|| format!("row {} has no AlternateTreeVersionsKey", row.index()))?;
    u32::try_from(version).map_err(|err| err.to_string())
}

/// The columns that both tables have.
struct Common {
    index: u32,
    jewel_type: u32,
    passive_kinds: Vec<i32>,
    stat_count: usize,
    spawn_weight: u32,
}

fn common(row: DatRow<'_>) -> Result<Common, String> {
    Ok(Common {
        index: u32::try_from(row.index()).map_err(|err| err.to_string())?,
        jewel_type: jewel_type(row)?,
        passive_kinds: int_list(row, "PassiveType")?,
        stat_count: list_len(row, "StatsKeys")?,
        spawn_weight: unsigned(row, "SpawnWeight")?,
    })
}

fn passive(row: DatRow<'_>) -> Result<AlternatePassive, String> {
    let Common {
        index,
        jewel_type,
        passive_kinds,
        stat_count,
        spawn_weight,
    } = common(row)?;
    let random = range(row, "Random")?;
    let count =
        |value: i32| u32::try_from(value).map_err(|_| format!("column Random holds {value}"));
    let stats = ["Stat1", "Stat2", "Stat3", "Stat4"].map(|column| range(row, column));
    let [a, b, c, d] = stats;
    Ok(AlternatePassive {
        index,
        id: text(row, "Id")?,
        jewel_type,
        passive_kinds,
        stat_count,
        stats: [a?, b?, c?, d?],
        spawn_weight,
        additions: [count(random.min)?, count(random.max)?],
    })
}

fn addition(row: DatRow<'_>) -> Result<AlternateAddition, String> {
    let Common {
        index,
        jewel_type,
        passive_kinds,
        stat_count,
        spawn_weight,
    } = common(row)?;
    Ok(AlternateAddition {
        index,
        jewel_type,
        passive_kinds,
        stat_count,
        stats: [range(row, "Stat1")?, range(row, "Stat2")?],
        spawn_weight,
    })
}

/// Reads the two tables. The column names are those of upstream `spec.lua`. Of the two
/// `SpawnWeight` columns of `AlternatePassiveAdditions`, the first is the weight.
pub(super) fn read_alternate_tables(install: &OpenInstall) -> Result<AlternateTables, String> {
    Ok(AlternateTables {
        passives: read_table(install, "AlternatePassiveSkills")?
            .rows()
            .map(passive)
            .collect::<Result<_, String>>()?,
        additions: read_table(install, "AlternatePassiveAdditions")?
            .rows()
            .map(addition)
            .collect::<Result<_, String>>()?,
    })
}
