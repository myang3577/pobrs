//! Shared typed `.datc64` table helpers used by game-file table extractors.

use std::collections::HashMap;
use std::path::Path;

use pob_core::Game;
use pob_game_files::{DatRow, DatTable, GameFiles, SpecSchema, Value};

use crate::assets::game_files::{GameInstall, OpenInstall};
pub(crate) use crate::assets::game_files::{key as col_key, text as col_str};
use crate::extract::pins::{Pin, game_pin, parse_pins};

/// Opens a local game install after checking its `client_build`, and loads its `.datc64` schema.
pub(crate) fn open_game_install(
    game: Game,
    install: &GameInstall,
) -> Result<(GameFiles, SpecSchema), String> {
    let open = install.open(game)?;
    Ok((open.files, open.schema))
}

/// Reads `pins_path`, verifies that `game` pins a `client_build`, and opens `install_path`.
pub(in crate::extract) fn open_pinned_install(
    game: Game,
    pins_path: &Path,
    install_path: &Path,
) -> Result<(OpenInstall, Pin, u32), String> {
    let pins_text = std::fs::read_to_string(pins_path)
        .map_err(|err| format!("failed to read {}: {err}", pins_path.display()))?;
    let mut pins = parse_pins(&pins_text)?;
    let _ = game_pin(&pins, game)?;
    let pin = pins
        .remove(game.as_str())
        .ok_or_else(|| format!("no pin for {game}"))?;
    let client_build = pin
        .client_build
        .ok_or_else(|| format!("pin for {game} has no client_build"))?;
    let open = GameInstall::vendored(install_path.to_path_buf(), client_build).open(game)?;
    Ok((open, pin, client_build))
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
    read_table_prefix(files, schema, game, name, usize::MAX)
}

/// Reads and parses a `.datc64` table using only the first `columns` columns of its layout from
/// `schema`. Use it for a table whose schema has more trailing columns than the client rows.
pub(crate) fn read_table_prefix(
    files: &GameFiles,
    schema: &SpecSchema,
    game: Game,
    name: &str,
    columns: usize,
) -> Result<DatTable, String> {
    let path = format!("{}/{name}.datc64", table_folder(game));
    let data = files
        .read(&path)
        .map_err(|err| format!("failed to read {path}: {err}"))?;
    let mut layout = schema.columns(name).map_err(|err| err.to_string())?;
    layout.truncate(columns);
    DatTable::parse(data, layout).map_err(|err| format!("failed to parse {path}: {err}"))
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

/// Reads an `Int` cell.
pub(crate) fn col_int(row: DatRow<'_>, column: &str) -> Result<i32, String> {
    match row.get(column).map_err(|err| err.to_string())? {
        Value::Int(value) => Ok(value),
        other => Err(format!("column {column} holds {other:?}, not an int")),
    }
}

/// Reads a `UInt` cell.
pub(crate) fn col_uint(row: DatRow<'_>, column: &str) -> Result<u32, String> {
    match row.get(column).map_err(|err| err.to_string())? {
        Value::UInt(value) => Ok(value),
        other => Err(format!("column {column} holds {other:?}, not a uint")),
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

/// Groups row indexes by a `Key` column, preserving table order.
pub(crate) fn group_by_key(
    table: &DatTable,
    column: &str,
) -> Result<HashMap<usize, Vec<usize>>, String> {
    let mut map: HashMap<usize, Vec<usize>> = HashMap::new();
    for row in table.rows() {
        if let Some(key) = col_key(row, column)? {
            map.entry(key).or_default().push(row.index());
        }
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

/// Resolves `(BaseItemTypes.Id, BaseItemTypes.Name)` from a row's `BaseItemType` key column.
pub(crate) fn base_id_and_name(
    row: DatRow<'_>,
    base_items: &DatTable,
) -> Result<Option<(String, String)>, String> {
    let Some(base) = col_key(row, "BaseItemType")?.and_then(|key| base_items.row(key)) else {
        return Ok(None);
    };
    Ok(Some((col_str(base, "Id")?, col_str(base, "Name")?)))
}

/// Decodes a `UTF-16LE` game text file (`.it`, `.csd`), stripping a leading `BOM` if present.
pub(crate) fn decode_utf16_le(bytes: &[u8]) -> Result<String, String> {
    if !bytes.len().is_multiple_of(2) {
        return Err(format!("UTF-16LE file has odd byte length {}", bytes.len()));
    }
    let mut units = bytes
        .as_chunks::<2>()
        .0
        .iter()
        .map(|chunk| u16::from_le_bytes(*chunk))
        .peekable();
    if units.peek() == Some(&0xFEFF) {
        let _ = units.next();
    }
    Ok(char::decode_utf16(units)
        .map(|ch| ch.unwrap_or(char::REPLACEMENT_CHARACTER))
        .collect())
}

#[cfg(test)]
pub(crate) fn encode_utf16_le(text: &str) -> Vec<u8> {
    let mut bytes = vec![0xFF, 0xFE];
    for unit in text.encode_utf16() {
        bytes.extend_from_slice(&unit.to_le_bytes());
    }
    bytes
}

#[cfg(test)]
pub(crate) fn test_dat_col(
    name: &str,
    ty: pob_game_files::ColumnType,
    list: bool,
) -> pob_game_files::DatColumn {
    pob_game_files::DatColumn {
        name: name.to_owned(),
        ty,
        list,
    }
}

/// A table with the columns `cols` and the rows `rows`.
#[cfg(test)]
pub(crate) fn test_dat_table(
    cols: Vec<pob_game_files::DatColumn>,
    rows: &[Vec<Value>],
) -> Result<DatTable, String> {
    let bytes = pob_game_files::testing::datc64(&cols, rows)?;
    DatTable::parse(bytes, cols).map_err(|err| err.to_string())
}

#[cfg(test)]
pub(crate) fn with_synthetic_tables<T>(
    game: Game,
    tag: &str,
    tables: &[(&str, &[pob_game_files::DatColumn], Vec<u8>)],
    run: impl FnOnce(&GameFiles, &SpecSchema) -> Result<T, String>,
) -> Result<T, String> {
    let folder = table_folder(game);
    let schema_refs: Vec<(&str, &[pob_game_files::DatColumn])> = tables
        .iter()
        .map(|(name, cols, _)| (*name, *cols))
        .collect();
    let owned: Vec<(String, &[u8])> = tables
        .iter()
        .map(|(name, _, bytes)| (format!("{folder}/{name}.datc64"), bytes.as_slice()))
        .collect();
    let file_refs: Vec<(&str, &[u8])> = owned.iter().map(|(p, b)| (p.as_str(), *b)).collect();
    let dir = pob_game_files::testing::temp_dir(tag).map_err(|err| err.to_string())?;
    pob_game_files::testing::write_install(
        &dir,
        pob_game_files::testing::Layout::Folder,
        &file_refs,
    )
    .map_err(|err| err.to_string())?;
    let files = GameFiles::open(&dir).map_err(|err| err.to_string())?;
    let res = run(&files, &SpecSchema::from_tables(&schema_refs));
    let _ = std::fs::remove_dir_all(&dir);
    res
}
