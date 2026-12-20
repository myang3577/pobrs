//! `.datc64` tables and `spec.lua` text.

use std::fmt::Write as _;

use crate::dat::{ColumnType, DatColumn, Value};

const DATA_MARKER: [u8; 8] = [0xBB; 8];
const NULL_KEY: u64 = 0xFEFE_FEFE_FEFE_FEFE;

/// The bytes of a `.datc64` table with `rows` in the layout of `columns`. Each row holds one
/// value per column, of the column type: a [`Value::List`] for a list column.
///
/// # Errors
///
/// Returns an error if a value does not fit the type of its column.
pub fn datc64(columns: &[DatColumn], rows: &[Vec<Value>]) -> Result<Vec<u8>, String> {
    let mut fixed = Vec::new();
    // The variable data starts with the marker, and offsets count from the marker.
    let mut variable = DATA_MARKER.to_vec();
    for row in rows {
        for (column, value) in columns.iter().zip(row) {
            if let (true, Value::List(items)) = (column.list, value) {
                let offset = variable.len() as u64;
                for item in items {
                    let cell = cell(column.ty, item, &mut variable)?;
                    variable.extend_from_slice(&cell);
                }
                fixed.extend_from_slice(&(items.len() as u64).to_le_bytes());
                fixed.extend_from_slice(&offset.to_le_bytes());
            } else {
                let cell = cell(column.ty, value, &mut variable)?;
                fixed.extend_from_slice(&cell);
            }
        }
    }
    let mut out = u32::try_from(rows.len())
        .unwrap_or(u32::MAX)
        .to_le_bytes()
        .to_vec();
    out.extend_from_slice(&fixed);
    out.extend_from_slice(&variable);
    Ok(out)
}

/// The fixed-size bytes of one value. A string goes to `variable`, and the cell holds its offset.
fn cell(ty: ColumnType, value: &Value, variable: &mut Vec<u8>) -> Result<Vec<u8>, String> {
    Ok(match (ty, value) {
        (ColumnType::Bool, Value::Bool(flag)) => vec![u8::from(*flag)],
        (ColumnType::Int, Value::Int(number)) => number.to_le_bytes().to_vec(),
        (ColumnType::UInt16, Value::UInt(number)) => u16::try_from(*number)
            .unwrap_or(u16::MAX)
            .to_le_bytes()
            .to_vec(),
        (ColumnType::UInt | ColumnType::Enum, Value::UInt(number)) => number.to_le_bytes().to_vec(),
        (ColumnType::Float, Value::Float(number)) => number.to_le_bytes().to_vec(),
        (ColumnType::Interval, Value::Interval(min, max)) => {
            [min.to_le_bytes(), max.to_le_bytes()].concat()
        }
        (ColumnType::String, Value::String(text)) => {
            let offset = variable.len() as u64;
            variable.extend(text.encode_utf16().flat_map(u16::to_le_bytes));
            variable.extend_from_slice(&[0; 4]);
            offset.to_le_bytes().to_vec()
        }
        (ColumnType::ShortKey, Value::Key(key)) => key_bytes(*key).to_vec(),
        (ColumnType::Key, Value::Key(key)) => [key_bytes(*key), [0; 8]].concat(),
        (ty, value) => return Err(format!("a {ty:?} column cannot hold {value:?}")),
    })
}

fn key_bytes(key: Option<usize>) -> [u8; 8] {
    key.map_or(NULL_KEY, |row| row as u64).to_le_bytes()
}

/// `spec.lua` text with the layouts of `tables` (the file name without the extension).
#[must_use]
pub fn spec_lua(tables: &[(&str, &[DatColumn])]) -> String {
    let mut out = String::from("return {\n");
    for (name, columns) in tables {
        let _ = writeln!(out, "\t{}={{", name.to_ascii_lowercase());
        for (number, column) in columns.iter().enumerate() {
            let _ = write!(
                out,
                "\t\t[{}]={{\n\t\t\tlist={},\n\t\t\tname=\"{}\",\n\t\t\trefTo=\"\",\n\t\t\t\
                 type=\"{}\",\n\t\t\twidth=150\n\t\t}},\n",
                number + 1,
                column.list,
                column.name,
                spec_type(column.ty)
            );
        }
        out.push_str("\t},\n");
    }
    out.push_str("}\n");
    out
}

const fn spec_type(ty: ColumnType) -> &'static str {
    match ty {
        ColumnType::Bool => "Bool",
        ColumnType::Int => "Int",
        ColumnType::UInt => "UInt",
        ColumnType::UInt16 => "UInt16",
        ColumnType::Float => "Float",
        ColumnType::Interval => "Interval",
        ColumnType::String => "String",
        ColumnType::Enum => "Enum",
        ColumnType::ShortKey => "ShortKey",
        ColumnType::Key => "Key",
    }
}
