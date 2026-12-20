//! Reads the `.datc64` tables of the skill export as upstream `Export/Classes/DatFile.lua` gives
//! them to the export scripts.

use std::cell::RefCell;
use std::collections::{BTreeMap, HashMap};
use std::rc::Rc;

use pob_game_files::{DatRow, DatTable, Value};

use crate::assets::game_files::{OpenInstall, read_table};

/// The tables that an extractor reads, by name.
pub(in crate::extract) struct Dat {
    tables: BTreeMap<&'static str, DatTable>,
    key_indexes: RefCell<HashMap<(&'static str, &'static str), Rc<KeyIndex>>>,
    str_indexes: RefCell<HashMap<(&'static str, &'static str), Rc<StrIndex>>>,
}

/// Rows by the target row of a `Key` column, in row order.
type KeyIndex = HashMap<usize, Vec<usize>>;
/// First row index by a `String` column value, as `GetRow`.
type StrIndex = HashMap<String, usize>;

impl Dat {
    /// Reads the tables `names` of the install.
    pub(in crate::extract) fn load(
        install: &OpenInstall,
        names: &[&'static str],
    ) -> Result<Self, String> {
        let mut tables = BTreeMap::new();
        for &name in names {
            tables.insert(name, read_table(install, name)?);
        }
        Ok(Self::from_tables(tables))
    }

    pub(in crate::extract) fn from_tables(tables: BTreeMap<&'static str, DatTable>) -> Self {
        Self {
            tables,
            key_indexes: RefCell::new(HashMap::new()),
            str_indexes: RefCell::new(HashMap::new()),
        }
    }

    fn table(&self, name: &'static str) -> Result<&DatTable, String> {
        self.tables
            .get(name)
            .ok_or_else(|| format!("the extractor does not read the table {name}"))
    }

    /// Every row of `table`, as `Rows()`.
    pub(in crate::extract) fn rows(&self, table: &'static str) -> Result<Vec<Row<'_>>, String> {
        Ok(self
            .table(table)?
            .rows()
            .map(|cells| Row {
                dat: self,
                table,
                cells,
            })
            .collect())
    }

    /// The row of `table` at a 0-based index, or `None` past the end (a reference that Lua reads
    /// as `nil`).
    pub(in crate::extract) fn row(
        &self,
        table: &'static str,
        index: usize,
    ) -> Result<Option<Row<'_>>, String> {
        Ok(self.table(table)?.row(index).map(|cells| Row {
            dat: self,
            table,
            cells,
        }))
    }

    /// The first row whose `String` column `column` is `value`, as `GetRow`.
    pub(in crate::extract) fn row_by_str(
        &self,
        table: &'static str,
        column: &'static str,
        value: &str,
    ) -> Result<Option<Row<'_>>, String> {
        let index = self.str_index(table, column)?;
        match index.get(value).copied() {
            Some(row_index) => self.row(table, row_index),
            None => Ok(None),
        }
    }

    /// The rows whose `Key` column `column` references `target`, as `GetRowList`. A row of a list
    /// column matches when any element references `target`.
    pub(in crate::extract) fn row_list(
        &self,
        table: &'static str,
        column: &'static str,
        target: Row<'_>,
    ) -> Result<Vec<Row<'_>>, String> {
        let index = self.key_index(table, column)?;
        let mut rows = Vec::new();
        for &row in index.get(&target.index()).into_iter().flatten() {
            rows.extend(self.row(table, row)?);
        }
        Ok(rows)
    }

    /// The first row whose `Key` column `column` references `target`, as `GetRow`. `GetRow`
    /// compares a list cell with a row, which never matches, so call it for single keys only.
    pub(in crate::extract) fn row_by_key(
        &self,
        table: &'static str,
        column: &'static str,
        target: Row<'_>,
    ) -> Result<Option<Row<'_>>, String> {
        Ok(self.row_list(table, column, target)?.first().copied())
    }

    fn str_index(&self, table: &'static str, column: &'static str) -> Result<Rc<StrIndex>, String> {
        if let Some(index) = self.str_indexes.borrow().get(&(table, column)) {
            return Ok(Rc::clone(index));
        }
        let mut index = StrIndex::new();
        for row in self.table(table)?.rows() {
            let Value::String(text) = row.get(column).map_err(|err| err.to_string())? else {
                return Err(format!("{table}.{column} is not a string column"));
            };
            index.entry(text).or_insert(row.index());
        }
        let index = Rc::new(index);
        self.str_indexes
            .borrow_mut()
            .insert((table, column), Rc::clone(&index));
        Ok(index)
    }

    fn key_index(&self, table: &'static str, column: &'static str) -> Result<Rc<KeyIndex>, String> {
        if let Some(index) = self.key_indexes.borrow().get(&(table, column)) {
            return Ok(Rc::clone(index));
        }
        let mut index = KeyIndex::new();
        for row in self.table(table)?.rows() {
            let targets: Vec<usize> = match row.get(column).map_err(|err| err.to_string())? {
                Value::Key(key) => key.into_iter().collect(),
                // `ipairs` stops at the first null key.
                Value::List(items) => items.iter().map_while(Value::as_key).collect(),
                other => return Err(format!("column {column} holds {other:?}, not a key")),
            };
            for target in targets {
                let rows: &mut Vec<usize> = index.entry(target).or_default();
                if rows.last() != Some(&row.index()) {
                    rows.push(row.index());
                }
            }
        }
        let index = Rc::new(index);
        self.key_indexes
            .borrow_mut()
            .insert((table, column), Rc::clone(&index));
        Ok(index)
    }
}

/// A row of a [`Dat`] table, as the row object of upstream's row cache.
#[derive(Clone, Copy)]
pub(in crate::extract) struct Row<'a> {
    dat: &'a Dat,
    table: &'static str,
    cells: DatRow<'a>,
}

impl Row<'_> {
    /// The 0-based row index. Upstream's `_rowIndex` is this index plus 1.
    pub(in crate::extract) const fn index(&self) -> usize {
        self.cells.index()
    }

    fn get(&self, column: &str) -> Result<Value, String> {
        self.cells
            .get(column)
            .map_err(|err| format!("{}.{column}: {err}", self.table))
    }

    pub(in crate::extract) fn str(&self, column: &str) -> Result<String, String> {
        match self.get(column)? {
            Value::String(text) => Ok(text),
            other => Err(self.mismatch(column, &other, "a string")),
        }
    }

    pub(in crate::extract) fn int(&self, column: &str) -> Result<i32, String> {
        match self.get(column)? {
            Value::Int(value) => Ok(value),
            other => Err(self.mismatch(column, &other, "an int")),
        }
    }

    /// An `Interval` cell `(min, max)`.
    pub(in crate::extract) fn interval(&self, column: &str) -> Result<(i32, i32), String> {
        match self.get(column)? {
            Value::Interval(min, max) => Ok((min, max)),
            other => Err(self.mismatch(column, &other, "an interval")),
        }
    }

    /// A `Float` cell as the Lua number that it reads as.
    pub(in crate::extract) fn float(&self, column: &str) -> Result<f64, String> {
        match self.get(column)? {
            Value::Float(value) => Ok(f64::from(value)),
            other => Err(self.mismatch(column, &other, "a float")),
        }
    }

    pub(in crate::extract) fn flag(&self, column: &str) -> Result<bool, String> {
        match self.get(column)? {
            Value::Bool(value) => Ok(value),
            other => Err(self.mismatch(column, &other, "a bool")),
        }
    }

    /// An `Int` list cell as Lua numbers.
    pub(in crate::extract) fn ints(&self, column: &str) -> Result<Vec<f64>, String> {
        self.numbers(column, |item| match item {
            Value::Int(value) => Some(f64::from(*value)),
            _ => None,
        })
    }

    /// A `Float` list cell as Lua numbers.
    pub(in crate::extract) fn floats(&self, column: &str) -> Result<Vec<f64>, String> {
        self.numbers(column, |item| match item {
            Value::Float(value) => Some(f64::from(*value)),
            _ => None,
        })
    }

    fn numbers(
        &self,
        column: &str,
        number: impl Fn(&Value) -> Option<f64>,
    ) -> Result<Vec<f64>, String> {
        let Value::List(items) = self.get(column)? else {
            return Err(format!("{}.{column} is not a list", self.table));
        };
        items
            .iter()
            .map(|item| number(item).ok_or_else(|| self.mismatch(column, item, "a number")))
            .collect()
    }

    /// The row of `table` that the `Key` cell `column` references, or `None` for a null key or a
    /// row past the end, which Lua reads as `nil`.
    pub(in crate::extract) fn link(
        &self,
        column: &str,
        table: &'static str,
    ) -> Result<Option<Self>, String> {
        match self.get(column)? {
            Value::Key(None) => Ok(None),
            Value::Key(Some(key)) => self.dat.row(table, key),
            other => Err(self.mismatch(column, &other, "a key")),
        }
    }

    /// The rows of `table` that the `Key` list cell `column` references, up to the first null or
    /// missing row, where Lua's `ipairs` stops.
    pub(in crate::extract) fn links(
        &self,
        column: &str,
        table: &'static str,
    ) -> Result<Vec<Self>, String> {
        let Value::List(items) = self.get(column)? else {
            return Err(format!("{}.{column} is not a list", self.table));
        };
        let mut rows = Vec::with_capacity(items.len());
        for item in items {
            let Value::Key(key) = item else {
                return Err(self.mismatch(column, &item, "a key"));
            };
            match key
                .map(|key| self.dat.row(table, key))
                .transpose()?
                .flatten()
            {
                Some(row) => rows.push(row),
                None => break,
            }
        }
        Ok(rows)
    }

    /// The `Id` text of each row that the `Key` list cell `column` references.
    pub(in crate::extract) fn link_ids(
        &self,
        column: &str,
        table: &'static str,
    ) -> Result<Vec<String>, String> {
        self.links(column, table)?
            .iter()
            .map(|row| row.str("Id"))
            .collect()
    }

    fn mismatch(&self, column: &str, value: &Value, expected: &str) -> String {
        format!("{}.{column} holds {value:?}, not {expected}", self.table)
    }
}
