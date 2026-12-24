//! Synthetic client tables with the vendored layouts.

use pob_core::Game;
use pob_game_files::testing::datc64;
use pob_game_files::{ColumnType, DatColumn, Value};

use super::super::client::Client;
use crate::assets::game_files::vendored_schema;
use crate::extract::tables::with_synthetic_tables;

/// The cells of a row by column name. The other cells have the default of their type.
pub(super) type Row<'a> = &'a [(&'a str, Value)];

pub(super) fn text(value: &str) -> Value {
    Value::String(value.to_owned())
}

pub(super) const fn key(row: usize) -> Value {
    Value::Key(Some(row))
}

pub(super) fn keys(rows: &[usize]) -> Value {
    Value::List(rows.iter().copied().map(key).collect())
}

pub(super) fn ints(values: &[i32]) -> Value {
    Value::List(values.iter().copied().map(Value::Int).collect())
}

fn default_value(column: &DatColumn) -> Value {
    if column.list {
        return Value::List(Vec::new());
    }
    match column.ty {
        ColumnType::Bool => Value::Bool(false),
        ColumnType::Int => Value::Int(0),
        ColumnType::UInt | ColumnType::UInt16 | ColumnType::Enum => Value::UInt(0),
        ColumnType::Float => Value::Float(0.0),
        ColumnType::Interval => Value::Interval(0, 0),
        ColumnType::String => text(""),
        ColumnType::ShortKey | ColumnType::Key => Value::Key(None),
    }
}

fn cells(columns: &[DatColumn], row: Row<'_>) -> Result<Vec<Value>, String> {
    let mut cells: Vec<Value> = columns.iter().map(default_value).collect();
    for (name, value) in row {
        let index = columns
            .iter()
            .position(|column| column.name == *name)
            .ok_or_else(|| format!("no column {name}"))?;
        cells[index] = value.clone();
    }
    Ok(cells)
}

/// Runs `run` with a client that has `tables`.
pub(super) fn with_client<T>(
    game: Game,
    tag: &str,
    tables: &[(&str, &[Row<'_>])],
    run: impl FnOnce(&Client<'_>) -> Result<T, String>,
) -> Result<T, String> {
    let schema = vendored_schema(game)?;
    let mut built = Vec::new();
    for (name, rows) in tables {
        let columns = schema.columns(name).map_err(|err| err.to_string())?;
        let rows = rows
            .iter()
            .map(|row| cells(&columns, row).map_err(|err| format!("{name}: {err}")))
            .collect::<Result<Vec<_>, _>>()?;
        let bytes = datc64(&columns, &rows)?;
        built.push((*name, columns, bytes));
    }
    let tables: Vec<(&str, &[DatColumn], Vec<u8>)> = built
        .iter()
        .map(|(name, columns, bytes)| (*name, columns.as_slice(), bytes.clone()))
        .collect();
    with_synthetic_tables(game, tag, &tables, |files, schema| {
        run(&Client {
            files,
            schema,
            game,
        })
    })
}
