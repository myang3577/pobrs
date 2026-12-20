//! Shared game-install opening and typed `.datc64` table helpers used by `item_art` and `bases`.

use std::collections::HashMap;
use std::fs;
use std::path::Path;

use pob_core::Game;
use pob_game_files::{DatRow, DatTable, GameFiles, SpecSchema, Value, client_build};

/// Opens a local game install after checking its `client_build`, and parses `spec.lua`.
pub(crate) fn open_game_install(
    game: Game,
    install: &Path,
    spec_path: &Path,
    expected_build: u32,
) -> Result<(GameFiles, SpecSchema), String> {
    let installed = client_build(install).map_err(|err| err.to_string())?;
    if installed != expected_build {
        return Err(format!(
            "the installed {game} client is build {installed}, but docs/upstream-pins.toml pins \
             client_build {expected_build}. Update the client, or update the pin with the \
             upstream sync"
        ));
    }
    let files = GameFiles::open(install)
        .map_err(|err| format!("failed to open {}: {err}", install.display()))?;
    let spec = fs::read_to_string(spec_path)
        .map_err(|err| format!("failed to read {}: {err}", spec_path.display()))?;
    let schema = SpecSchema::parse(&spec)
        .map_err(|err| format!("failed to parse {}: {err}", spec_path.display()))?;
    Ok((files, schema))
}

/// Folder of `.datc64` tables inside the game bundle index.
pub(crate) const fn table_folder(game: Game) -> &'static str {
    match game {
        Game::Poe1 => "Data",
        Game::Poe2 => "Data/Balance",
    }
}

/// Reads and parses a `.datc64` table using its layout from `schema`.
pub(crate) fn read_table(
    files: &GameFiles,
    schema: &SpecSchema,
    game: Game,
    name: &str,
) -> Result<DatTable, String> {
    let path = format!("{}/{name}.datc64", table_folder(game));
    let data = files
        .read(&path)
        .map_err(|err| format!("failed to read {path}: {err}"))?;
    let columns = schema.columns(name).map_err(|err| err.to_string())?;
    DatTable::parse(data, columns).map_err(|err| format!("failed to parse {path}: {err}"))
}

/// Reads an optional `.datc64` table, returning `None` when absent from the bundle or schema.
pub(crate) fn read_optional_table(
    files: &GameFiles,
    schema: &SpecSchema,
    game: Game,
    name: &str,
) -> Result<Option<DatTable>, String> {
    let path = format!("{}/{name}.datc64", table_folder(game));
    if !files.contains(&path) || schema.table(name).is_none() {
        return Ok(None);
    }
    read_table(files, schema, game, name).map(Some)
}

/// Reads a `String` cell.
pub(crate) fn col_str(row: DatRow<'_>, column: &str) -> Result<String, String> {
    match row.get(column).map_err(|err| err.to_string())? {
        Value::String(text) => Ok(text),
        other => Err(format!("column {column} holds {other:?}, not a string")),
    }
}

/// Reads an `Int` cell.
pub(crate) fn col_int(row: DatRow<'_>, column: &str) -> Result<i32, String> {
    match row.get(column).map_err(|err| err.to_string())? {
        Value::Int(value) => Ok(value),
        other => Err(format!("column {column} holds {other:?}, not an int")),
    }
}

/// Reads a `Bool` cell.
pub(crate) fn col_bool(row: DatRow<'_>, column: &str) -> Result<bool, String> {
    match row.get(column).map_err(|err| err.to_string())? {
        Value::Bool(value) => Ok(value),
        other => Err(format!("column {column} holds {other:?}, not a bool")),
    }
}

/// Reads an `Interval` cell.
pub(crate) fn col_interval(row: DatRow<'_>, column: &str) -> Result<(i32, i32), String> {
    match row.get(column).map_err(|err| err.to_string())? {
        Value::Interval(min, max) => Ok((min, max)),
        other => Err(format!("column {column} holds {other:?}, not an interval")),
    }
}

/// Reads a nullable `Key` or `ShortKey` cell.
pub(crate) fn col_key(row: DatRow<'_>, column: &str) -> Result<Option<usize>, String> {
    match row.get(column).map_err(|err| err.to_string())? {
        Value::Key(key) => Ok(key),
        other => Err(format!("column {column} holds {other:?}, not a key")),
    }
}

/// Reads a `Key[]` list cell, skipping null keys.
pub(crate) fn col_key_list(row: DatRow<'_>, column: &str) -> Result<Vec<usize>, String> {
    match row.get(column).map_err(|err| err.to_string())? {
        Value::List(items) => {
            let mut keys = Vec::with_capacity(items.len());
            for item in items {
                match item {
                    Value::Key(Some(key)) => keys.push(key),
                    Value::Key(None) => {}
                    other => {
                        return Err(format!(
                            "column {column} list element holds {other:?}, not a key"
                        ));
                    }
                }
            }
            Ok(keys)
        }
        other => Err(format!("column {column} holds {other:?}, not a list")),
    }
}

/// Reads an `Int[]` list cell.
pub(crate) fn col_int_list(row: DatRow<'_>, column: &str) -> Result<Vec<i32>, String> {
    match row.get(column).map_err(|err| err.to_string())? {
        Value::List(items) => items
            .into_iter()
            .map(|item| match item {
                Value::Int(value) => Ok(value),
                other => Err(format!(
                    "column {column} list element holds {other:?}, not an int"
                )),
            })
            .collect(),
        other => Err(format!("column {column} holds {other:?}, not a list")),
    }
}

/// Indexes rows by a `Key` column (first row wins, matching upstream `GetRow`).
pub(crate) fn index_by_key(
    table: &DatTable,
    column: &str,
) -> Result<HashMap<usize, usize>, String> {
    let mut map = HashMap::with_capacity(table.row_count());
    for row in table.rows() {
        if let Some(key) = col_key(row, column)? {
            map.entry(key).or_insert(row.index());
        }
    }
    Ok(map)
}

/// Indexes rows by a `String` column (first row wins, matching upstream `GetRow`).
pub(crate) fn index_by_str(
    table: &DatTable,
    column: &str,
) -> Result<HashMap<String, usize>, String> {
    let mut map = HashMap::with_capacity(table.row_count());
    for row in table.rows() {
        let value = col_str(row, column)?;
        map.entry(value).or_insert(row.index());
    }
    Ok(map)
}

/// Counts rows per `Key` column value.
pub(crate) fn count_by_key(
    table: &DatTable,
    column: &str,
) -> Result<HashMap<usize, usize>, String> {
    let mut map = HashMap::new();
    for row in table.rows() {
        if let Some(key) = col_key(row, column)? {
            *map.entry(key).or_insert(0) += 1;
        }
    }
    Ok(map)
}
