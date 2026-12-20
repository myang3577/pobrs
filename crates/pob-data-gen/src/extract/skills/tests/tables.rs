//! Builds small `.datc64` tables for the skill export tests.

use std::collections::BTreeMap;

use pob_game_files::testing::datc64;
use pob_game_files::{ColumnType, DatColumn, DatTable, Value};

use pob_core::Game;

use super::super::dat::Dat;
use super::super::encode::{self, EncodedSkills};
use super::super::gem_list::GemList;
use super::super::rules::GlobalTables;
use super::super::template::{Directives, Template};

/// The table builders and cell values of the tests.
pub(super) mod prelude {
    pub(in super::super) use super::{
        Tables, add_costs, add_gem_tags, add_ids, add_stats, b, col, export, f, floats, i,
        int_columns, ints, k, keys, list, null, s, skill_gem_columns, zeros,
    };
}

/// A column of a test table: its name, its type, and whether it holds a list.
pub(super) type Column = (&'static str, ColumnType, bool);

/// The tables of a test, by name.
#[derive(Default)]
pub(super) struct Tables(BTreeMap<&'static str, DatTable>);

impl Tables {
    pub(super) fn add(
        mut self,
        name: &'static str,
        columns: &[Column],
        rows: &[Vec<Value>],
    ) -> Result<Self, String> {
        let columns: Vec<DatColumn> = columns
            .iter()
            .map(|(name, ty, list)| DatColumn {
                name: (*name).to_owned(),
                ty: *ty,
                list: *list,
            })
            .collect();
        let bytes = datc64(&columns, rows)?;
        let table = DatTable::parse(bytes, columns).map_err(|err| err.to_string())?;
        self.0.insert(name, table);
        Ok(self)
    }

    pub(super) fn dat(self) -> Dat {
        Dat::from_tables(self.0)
    }
}

pub(super) const fn col(name: &'static str, ty: ColumnType) -> Column {
    (name, ty, false)
}

pub(super) const fn list(name: &'static str, ty: ColumnType) -> Column {
    (name, ty, true)
}

pub(super) fn s(text: &str) -> Value {
    Value::String(text.to_owned())
}

pub(super) const fn i(value: i32) -> Value {
    Value::Int(value)
}

pub(super) const fn f(value: f32) -> Value {
    Value::Float(value)
}

pub(super) const fn b(value: bool) -> Value {
    Value::Bool(value)
}

pub(super) const fn k(row: usize) -> Value {
    Value::Key(Some(row))
}

pub(super) const fn null() -> Value {
    Value::Key(None)
}

pub(super) fn keys(rows: &[usize]) -> Value {
    Value::List(rows.iter().map(|row| k(*row)).collect())
}

pub(super) fn ints(values: &[i32]) -> Value {
    Value::List(values.iter().map(|value| i(*value)).collect())
}

pub(super) fn floats(values: &[f32]) -> Value {
    Value::List(values.iter().map(|value| f(*value)).collect())
}

/// `(Id, CannotGrantToMinion)` rows of `Stats`.
pub(super) fn add_stats(tables: Tables, stats: &[(&str, bool)]) -> Result<Tables, String> {
    let rows: Vec<Vec<Value>> = stats
        .iter()
        .map(|(id, not_minion)| vec![s(id), b(*not_minion)])
        .collect();
    tables.add(
        "Stats",
        &[
            col("Id", ColumnType::String),
            col("CannotGrantToMinion", ColumnType::Bool),
        ],
        &rows,
    )
}

/// Rows of a table with one `String` column `Id`.
pub(super) fn add_ids(tables: Tables, name: &'static str, ids: &[&str]) -> Result<Tables, String> {
    let rows: Vec<Vec<Value>> = ids.iter().map(|id| vec![s(id)]).collect();
    tables.add(name, &[col("Id", ColumnType::String)], &rows)
}

/// `(Id, Name)` rows of `GemTags`.
pub(super) fn add_gem_tags(tables: Tables, tags: &[(&str, &str)]) -> Result<Tables, String> {
    let rows: Vec<Vec<Value>> = tags.iter().map(|(id, name)| vec![s(id), s(name)]).collect();
    tables.add(
        "GemTags",
        &[
            col("Id", ColumnType::String),
            col("Name", ColumnType::String),
        ],
        &rows,
    )
}

/// The `Mana` cost type, and the interpolation bases 1 and 2.
pub(super) fn add_costs(tables: Tables) -> Result<Tables, String> {
    tables
        .add(
            "CostTypes",
            &[col("Resource", ColumnType::String)],
            &[vec![s("Mana")]],
        )?
        .add(
            "EffectivenessCostConstants",
            &[col("Value", ColumnType::Float)],
            &[vec![f(1.0)], vec![f(2.0)]],
        )
}

/// `Int` columns of level values that a test leaves at zero.
pub(super) fn int_columns(names: &[&'static str]) -> Vec<Column> {
    names
        .iter()
        .map(|name| col(name, ColumnType::Int))
        .collect()
}

/// A zero for each of `names`.
pub(super) fn zeros(names: &[&str]) -> Vec<Value> {
    names.iter().map(|_| i(0)).collect()
}

/// Export the synthetic tables and the authored template through the production encoder.
pub(super) fn export(
    game: Game,
    template: &str,
    directives: &mut impl Directives,
    dat: &Dat,
    list: &GemList,
) -> Result<EncodedSkills, String> {
    let data_src = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data-src");
    let globals = GlobalTables::read(&data_src, game)?;
    let mut skills = Template::new(&globals);
    skills.read(std::path::Path::new("fixture.txt"), template, directives)?;
    encode::encode(
        game,
        &globals,
        directives.gems().read_list(dat, list)?,
        skills.finish(),
    )
}

pub(super) fn assert_export(actual: &EncodedSkills, expected: &str) -> Result<(), String> {
    let bytes = super::super::cli::json_bytes(actual)?;
    let actual: serde_json::Value =
        serde_json::from_slice(&bytes).map_err(|err| err.to_string())?;
    let expected: serde_json::Value =
        serde_json::from_str(expected).map_err(|err| err.to_string())?;
    assert_eq!(actual, expected);
    Ok(())
}

/// The `SkillGems` columns that both exports read, with the gem effect list `effects`.
pub(super) fn skill_gem_columns(effects: &'static str) -> Vec<Column> {
    vec![
        col("BaseItemType", ColumnType::Key),
        col("Str", ColumnType::Int),
        col("Dex", ColumnType::Int),
        col("Int", ColumnType::Int),
        col("IsVaalGem", ColumnType::Bool),
        col("IsSupport", ColumnType::Bool),
        col("GemLevelProgression", ColumnType::Key),
        list(effects, ColumnType::Key),
    ]
}
