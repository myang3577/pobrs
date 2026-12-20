//! The `.datc64` table format. A file holds a row count (`u32`), fixed-size rows, and a variable
//! data section that starts with eight `0xBB` bytes. Strings and lists in a row are offsets into
//! the variable data section. The file does not hold its column layout; a schema gives it.

use serde::{Deserialize, Serialize};

use crate::error::Error;
use crate::reader::{Reader, to_usize};

const DATA_MARKER: [u8; 8] = [0xBB; 8];
const NULL_KEY: u64 = 0xFEFE_FEFE_FEFE_FEFE;

/// The type of a column, as upstream `spec.lua` names it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ColumnType {
    /// 1 byte.
    Bool,
    /// `i32`.
    Int,
    /// `u32`.
    UInt,
    /// `u16`.
    UInt16,
    /// `f32`.
    Float,
    /// Two `i32` values.
    Interval,
    /// An offset of a `UTF-16LE` string.
    String,
    /// A row index of a table (`u32`).
    Enum,
    /// A row index of the same or another table (`u64`).
    ShortKey,
    /// A row index of another table (`u64`) and 8 unused bytes.
    Key,
}

impl ColumnType {
    /// Maps an upstream `spec.lua` type name.
    #[must_use]
    pub fn from_spec(name: &str) -> Option<Self> {
        Some(match name {
            "Bool" => Self::Bool,
            "Int" => Self::Int,
            "UInt" => Self::UInt,
            "UInt16" => Self::UInt16,
            "Float" => Self::Float,
            "Interval" => Self::Interval,
            "String" => Self::String,
            "Enum" => Self::Enum,
            "ShortKey" => Self::ShortKey,
            "Key" => Self::Key,
            _ => return None,
        })
    }

    const fn size(self) -> usize {
        match self {
            Self::Bool => 1,
            Self::UInt16 => 2,
            Self::Int | Self::UInt | Self::Float | Self::Enum => 4,
            Self::Interval | Self::String | Self::ShortKey => 8,
            Self::Key => 16,
        }
    }
}

/// One column of a table layout.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DatColumn {
    /// The column name, or empty if the schema does not name it.
    pub name: String,
    /// The value type.
    pub ty: ColumnType,
    /// Whether the cell is a list of values (a `u64` count and a `u64` offset).
    pub list: bool,
}

impl DatColumn {
    const fn size(&self) -> usize {
        if self.list { 16 } else { self.ty.size() }
    }
}

/// A cell value.
#[derive(Debug, Clone, PartialEq)]
pub enum Value {
    /// A `Bool` cell.
    Bool(bool),
    /// An `Int` cell.
    Int(i32),
    /// A `UInt`, `UInt16`, or `Enum` cell.
    UInt(u32),
    /// A `Float` cell.
    Float(f32),
    /// An `Interval` cell.
    Interval(i32, i32),
    /// A `String` cell.
    String(String),
    /// A `Key` or `ShortKey` cell: a row index, or `None` for a null key.
    Key(Option<usize>),
    /// A list cell.
    List(Vec<Self>),
}

impl Value {
    /// The text of a `String` cell.
    #[must_use]
    pub fn as_str(&self) -> Option<&str> {
        match self {
            Self::String(text) => Some(text),
            _ => None,
        }
    }

    /// The row index of a non-null `Key` cell.
    #[must_use]
    pub const fn as_key(&self) -> Option<usize> {
        match self {
            Self::Key(key) => *key,
            _ => None,
        }
    }
}

/// A `.datc64` table and its column layout.
pub struct DatTable {
    data: Vec<u8>,
    row_count: usize,
    row_len: usize,
    data_offset: usize,
    columns: Vec<DatColumn>,
    column_offsets: Vec<usize>,
}

impl DatTable {
    /// Parses a table. The columns may cover only a prefix of each row.
    ///
    /// # Errors
    ///
    /// Returns an error if the file has no data marker, or the columns are wider than a row.
    pub fn parse(data: Vec<u8>, columns: Vec<DatColumn>) -> Result<Self, Error> {
        let row_count = Reader::new(&data).len_u32()?;
        let data_offset = data
            .windows(DATA_MARKER.len())
            .skip(4)
            .position(|window| window == DATA_MARKER)
            .map(|at| at + 4)
            .ok_or_else(|| Error::format("table has no data marker"))?;
        let all_rows = data_offset - 4;
        let row_len = all_rows.checked_div(row_count).unwrap_or(0);
        if row_len * row_count != all_rows {
            return Err(Error::format("table rows do not divide evenly"));
        }
        let mut column_offsets = Vec::with_capacity(columns.len());
        let mut width = 0;
        for column in &columns {
            column_offsets.push(width);
            width += column.size();
        }
        if row_count != 0 && width > row_len {
            return Err(Error::format(format!(
                "columns need {width} bytes but a row has {row_len}"
            )));
        }
        Ok(Self {
            data,
            row_count,
            row_len,
            data_offset,
            columns,
            column_offsets,
        })
    }

    /// The number of rows.
    #[must_use]
    pub const fn row_count(&self) -> usize {
        self.row_count
    }

    /// The byte length of a row.
    #[must_use]
    pub const fn row_len(&self) -> usize {
        self.row_len
    }

    /// The byte length of the columns that the schema describes.
    #[must_use]
    pub fn known_len(&self) -> usize {
        self.columns.iter().map(DatColumn::size).sum()
    }

    /// A row by index, or `None` past the end.
    #[must_use]
    pub const fn row(&self, index: usize) -> Option<DatRow<'_>> {
        if index < self.row_count {
            Some(DatRow { table: self, index })
        } else {
            None
        }
    }

    /// Every row.
    pub fn rows(&self) -> impl Iterator<Item = DatRow<'_>> {
        (0..self.row_count).map(|index| DatRow { table: self, index })
    }

    fn column_index(&self, name: &str) -> Result<usize, Error> {
        self.columns
            .iter()
            .position(|column| column.name == name)
            .ok_or_else(|| Error::NotFound(format!("column {name}")))
    }

    fn read_value(&self, ty: ColumnType, at: usize) -> Result<Value, Error> {
        let mut reader = Reader::new(&self.data);
        reader.bytes(at)?;
        Ok(match ty {
            // Matches upstream Dat64File.lua (`b:byte(o) == 1`): some columns typed as Bool (for
            // example `SkillGems.IsSupport` in PoE 2) store non-boolean values such as `2` for meta
            // gems.
            ColumnType::Bool => Value::Bool(reader.bytes(1)?[0] == 1),
            ColumnType::Int => Value::Int(i32::from_le_bytes(reader.array()?)),
            ColumnType::UInt | ColumnType::Enum => Value::UInt(reader.u32()?),
            ColumnType::UInt16 => Value::UInt(u32::from(u16::from_le_bytes(reader.array()?))),
            ColumnType::Float => Value::Float(f32::from_le_bytes(reader.array()?)),
            ColumnType::Interval => Value::Interval(
                i32::from_le_bytes(reader.array()?),
                i32::from_le_bytes(reader.array()?),
            ),
            ColumnType::String => {
                let offset = to_usize(reader.u64()?)?;
                Value::String(self.read_string(self.data_offset + offset)?)
            }
            ColumnType::ShortKey | ColumnType::Key => {
                let key = reader.u64()?;
                Value::Key(if key == NULL_KEY {
                    None
                } else {
                    Some(to_usize(key)?)
                })
            }
        })
    }

    fn read_string(&self, at: usize) -> Result<String, Error> {
        let bytes = self
            .data
            .get(at..)
            .ok_or_else(|| Error::format("string offset is out of range"))?;
        let units = bytes
            .as_chunks::<2>()
            .0
            .iter()
            .map(|unit| u16::from_le_bytes(*unit))
            .take_while(|unit| *unit != 0);
        char::decode_utf16(units)
            .collect::<Result<String, _>>()
            .map_err(|_| Error::format("string is not UTF-16"))
    }
}

/// One row of a [`DatTable`].
#[derive(Clone, Copy)]
pub struct DatRow<'a> {
    table: &'a DatTable,
    index: usize,
}

impl DatRow<'_> {
    /// The row index.
    #[must_use]
    pub const fn index(&self) -> usize {
        self.index
    }

    /// Reads the cell of a named column.
    ///
    /// # Errors
    ///
    /// Returns an error if the schema has no such column or the cell does not read.
    pub fn get(&self, name: &str) -> Result<Value, Error> {
        let table = self.table;
        let column_index = table.column_index(name)?;
        let column = &table.columns[column_index];
        let at = 4 + self.index * table.row_len + table.column_offsets[column_index];
        if !column.list {
            return table.read_value(column.ty, at);
        }
        let mut reader = Reader::new(&table.data);
        reader.bytes(at)?;
        let count = to_usize(reader.u64()?)?;
        let offset = to_usize(reader.u64()?)?;
        let start = table.data_offset + offset;
        (0..count)
            .map(|item| table.read_value(column.ty, start + item * column.ty.size()))
            .collect::<Result<Vec<_>, _>>()
            .map(Value::List)
    }
}

#[cfg(test)]
mod tests {
    use super::{ColumnType, DatColumn, DatTable, Value};

    #[test]
    fn reads_strings_keys_and_lists() {
        let mut data = 1u32.to_le_bytes().to_vec();
        // Row: String at 8, Key 2 (16 bytes), Int list of 2 at 30.
        data.extend_from_slice(&8u64.to_le_bytes());
        data.extend_from_slice(&2u64.to_le_bytes());
        data.extend_from_slice(&0u64.to_le_bytes());
        data.extend_from_slice(&2u64.to_le_bytes());
        data.extend_from_slice(&30u64.to_le_bytes());
        data.extend_from_slice(&[0xBB; 8]);
        data.extend(
            "Id\0\0"
                .encode_utf16()
                .flat_map(u16::to_le_bytes)
                .chain([0u8; 14]),
        );
        data.extend_from_slice(&7i32.to_le_bytes());
        data.extend_from_slice(&(-3i32).to_le_bytes());
        let column = |name: &str, ty, list| DatColumn {
            name: name.to_owned(),
            ty,
            list,
        };
        let columns = vec![
            column("Id", ColumnType::String, false),
            column("Ref", ColumnType::Key, false),
            column("Values", ColumnType::Int, true),
        ];
        let table = DatTable::parse(data, columns);
        let row = table.as_ref().ok().and_then(|table| table.row(0));
        let cell = |name| row.and_then(|row| row.get(name).ok());
        assert_eq!(cell("Id"), Some(Value::String("Id".to_owned())));
        assert_eq!(cell("Ref"), Some(Value::Key(Some(2))));
        assert_eq!(
            cell("Values"),
            Some(Value::List(vec![Value::Int(7), Value::Int(-3)]))
        );
    }

    #[test]
    fn bool_column_only_treats_one_as_true() {
        // Matches upstream Dat64File.lua (`b:byte(o) == 1`): PoE 2 `SkillGems.IsSupport` uses 2
        // for meta gems, which must read as `false`.
        let mut data = 3u32.to_le_bytes().to_vec();
        data.extend_from_slice(&[0u8, 1u8, 2u8]);
        data.extend_from_slice(&[0xBB; 8]);
        let columns = vec![DatColumn {
            name: "Flag".to_owned(),
            ty: ColumnType::Bool,
            list: false,
        }];
        let table = DatTable::parse(data, columns);
        let flags: Vec<_> = table
            .ok()
            .into_iter()
            .flat_map(|t| {
                (0..t.row_count())
                    .filter_map(move |i| t.row(i)?.get("Flag").ok())
                    .collect::<Vec<_>>()
            })
            .collect();
        assert_eq!(
            flags,
            [Value::Bool(false), Value::Bool(true), Value::Bool(false)]
        );
    }
}
