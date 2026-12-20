//! Reads the `.datc64` tables of a game install with the layouts of upstream `spec.lua`.

use pob_core::Game;
use pob_game_files::{DatRow, DatTable, Value};

use super::OpenInstall;

/// The folder of the game tables: upstream `GGPKData.lua` reads `PoE 1` tables from `Data/` and
/// `PoE 2` tables from `Data/Balance/`.
const fn table_folder(game: Game) -> &'static str {
    match game {
        Game::Poe1 => "Data",
        Game::Poe2 => "Data/Balance",
    }
}

/// Reads the table `name` (for example `BaseItemTypes`) of the install.
pub(crate) fn read_table(install: &OpenInstall, name: &str) -> Result<DatTable, String> {
    let path = format!("{}/{name}.datc64", table_folder(install.game));
    let data = install
        .files
        .read(&path)
        .map_err(|err| format!("failed to read {path}: {err}"))?;
    let columns = install
        .schema
        .columns(name)
        .map_err(|err| err.to_string())?;
    DatTable::parse(data, columns).map_err(|err| format!("failed to parse {path}: {err}"))
}

/// The text of the `String` cell `column`.
pub(crate) fn text(row: DatRow<'_>, column: &str) -> Result<String, String> {
    match row.get(column).map_err(|err| err.to_string())? {
        Value::String(text) => Ok(text),
        other => Err(format!("column {column} holds {other:?}, not a string")),
    }
}

/// The row index of the `Key` cell `column`, or `None` for a null key.
pub(crate) fn key(row: DatRow<'_>, column: &str) -> Result<Option<usize>, String> {
    match row.get(column).map_err(|err| err.to_string())? {
        Value::Key(key) => Ok(key),
        other => Err(format!("column {column} holds {other:?}, not a key")),
    }
}

/// The row indexes of the non-null keys of the `Key` list cell `column`.
pub(crate) fn keys(row: DatRow<'_>, column: &str) -> Result<Vec<usize>, String> {
    match row.get(column).map_err(|err| err.to_string())? {
        Value::List(values) => Ok(values.iter().filter_map(Value::as_key).collect()),
        other => Err(format!("column {column} holds {other:?}, not a key list")),
    }
}
