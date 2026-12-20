//! Values shared by the game-table readers and the skill template parser.

use std::collections::BTreeMap;

use crate::extract::data_files::lua_number;

#[derive(Clone, Debug, PartialEq)]
pub(in crate::extract::skills) enum Value {
    Nil,
    Boolean(bool),
    Number(f64),
    Text(String),
    Table(Table),
    Function,
}

#[derive(Clone, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub(in crate::extract::skills) enum Key {
    Index(i64),
    Name(String),
}

impl From<&str> for Key {
    fn from(value: &str) -> Self {
        Self::Name(value.to_owned())
    }
}

impl From<String> for Key {
    fn from(value: String) -> Self {
        Self::Name(value)
    }
}

impl From<i64> for Key {
    fn from(value: i64) -> Self {
        Self::Index(value)
    }
}

impl TryFrom<Value> for Key {
    type Error = String;

    fn try_from(value: Value) -> Result<Self, String> {
        match value {
            Value::Text(text) => Ok(Self::Name(text)),
            Value::Number(number) => Ok(Self::Index(integer(number)?)),
            _ => Err(format!("expected a string or integer key, got {value:?}")),
        }
    }
}

impl Value {
    pub(in crate::extract::skills) fn text(&self) -> Result<&str, String> {
        match self {
            Self::Text(text) => Ok(text),
            _ => Err(format!("expected a string, got {self:?}")),
        }
    }

    pub(in crate::extract::skills) fn number(&self) -> Result<f64, String> {
        match self {
            Self::Number(number) => Ok(*number),
            _ => Err(format!("expected a number, got {self:?}")),
        }
    }

    pub(in crate::extract::skills) fn table(&self) -> Result<&Table, String> {
        match self {
            Self::Table(table) => Ok(table),
            _ => Err(format!("expected a table, got {self:?}")),
        }
    }

    pub(in crate::extract::skills) fn is_nil(&self) -> bool {
        matches!(self, Self::Nil)
    }
}

impl From<String> for Value {
    fn from(value: String) -> Self {
        Self::Text(value)
    }
}

impl From<&str> for Value {
    fn from(value: &str) -> Self {
        Self::Text(value.to_owned())
    }
}

impl From<bool> for Value {
    fn from(value: bool) -> Self {
        Self::Boolean(value)
    }
}

impl From<f64> for Value {
    fn from(value: f64) -> Self {
        Self::Number(lua_number(value))
    }
}

impl From<i32> for Value {
    fn from(value: i32) -> Self {
        Self::Number(f64::from(value))
    }
}

impl From<u8> for Value {
    fn from(value: u8) -> Self {
        Self::Number(f64::from(value))
    }
}

impl From<Table> for Value {
    fn from(value: Table) -> Self {
        Self::Table(value)
    }
}

/// Mixed keyed and positional fields of a skill table. Absent entries represent Lua nils.
#[derive(Clone, Debug, Default, PartialEq)]
pub(in crate::extract::skills) struct Table(BTreeMap<Key, Value>);

impl Table {
    pub(in crate::extract::skills) fn set(&mut self, key: impl Into<Key>, value: impl Into<Value>) {
        let key = key.into();
        let value = value.into();
        if value.is_nil() {
            self.0.remove(&key);
        } else {
            self.0.insert(key, value);
        }
    }

    pub(in crate::extract::skills) fn get(&self, name: &str) -> &Value {
        self.0
            .get(&Key::Name(name.to_owned()))
            .unwrap_or(&Value::Nil)
    }

    pub(in crate::extract::skills) fn at(&self, index: i64) -> &Value {
        self.0.get(&Key::Index(index)).unwrap_or(&Value::Nil)
    }

    pub(in crate::extract::skills) fn entries(&self) -> impl Iterator<Item = (&Key, &Value)> {
        self.0.iter()
    }

    pub(in crate::extract::skills) fn ipairs(&self) -> impl Iterator<Item = &Value> {
        (1..)
            .map(|index| self.at(index))
            .take_while(|value| !value.is_nil())
    }

    /// The largest positive index, including entries beyond the end of ipairs.
    pub(in crate::extract::skills) fn last_index(&self) -> i64 {
        self.0
            .keys()
            .rev()
            .find_map(|key| match key {
                Key::Index(index) if *index > 0 => Some(*index),
                _ => None,
            })
            .unwrap_or(0)
    }

    pub(in crate::extract::skills) fn subtable(&mut self, name: &str) -> Result<&mut Self, String> {
        match self
            .0
            .entry(name.into())
            .or_insert_with(|| Value::Table(Self::default()))
        {
            Value::Table(table) => Ok(table),
            _ => Err(format!("expected table in {name}")),
        }
    }

    pub(in crate::extract::skills) fn sequence(
        values: impl IntoIterator<Item = impl Into<Value>>,
    ) -> Self {
        let mut table = Self::default();
        for (index, value) in (1..).zip(values) {
            table.set(index, value);
        }
        table
    }

    pub(in crate::extract::skills) fn fields(
        values: impl IntoIterator<Item = (impl Into<Key>, impl Into<Value>)>,
    ) -> Self {
        let mut table = Self::default();
        for (key, value) in values {
            table.set(key, value);
        }
        table
    }
}

pub(in crate::extract::skills) fn integer(number: f64) -> Result<i64, String> {
    // Formatting avoids a lossy cast and rejects nonintegral or out-of-range values.
    if number.fract() != 0.0 {
        return Err(format!("expected an integer, got {number}"));
    }
    format!("{number:.0}")
        .parse()
        .map_err(|err| format!("invalid integer {number}: {err}"))
}
