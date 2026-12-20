//! Table layouts from upstream Path of Building `src/Export/spec.lua` (MIT).
//!
//! The file is one Lua table literal that upstream's dat viewer writes: a table per `.datc64`
//! file (lower-case name), with a numbered list of columns. Each column has `list`, `name`,
//! `refTo`, `type`, and `width` fields.

use std::collections::HashMap;

use crate::dat::{ColumnType, DatColumn};
use crate::error::Error;

/// One column of a `spec.lua` table.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SchemaColumn {
    /// The column layout.
    pub column: DatColumn,
    /// The table that a key column refers to, or empty.
    pub ref_to: String,
}

/// The parsed `spec.lua`.
pub struct SpecSchema {
    tables: HashMap<String, Vec<SchemaColumn>>,
}

impl SpecSchema {
    /// Parses the text of `spec.lua`.
    ///
    /// # Errors
    ///
    /// Returns an error if a column has an unknown type or lacks a field.
    pub fn parse(text: &str) -> Result<Self, Error> {
        let mut tables = HashMap::new();
        let mut table: Option<(String, Vec<SchemaColumn>)> = None;
        let mut fields: HashMap<&str, &str> = HashMap::new();
        for line in text.lines() {
            let depth = line.len() - line.trim_start_matches('\t').len();
            let line = line.trim();
            match depth {
                1 if line.ends_with("={") => {
                    if let Some((name, columns)) = table.take() {
                        tables.insert(name, columns);
                    }
                    table = Some((line.trim_end_matches("={").to_owned(), Vec::new()));
                }
                2 if line.starts_with('}') => {
                    let column = column_from_fields(&fields)?;
                    if let Some((_, columns)) = table.as_mut() {
                        columns.push(column);
                    }
                    fields.clear();
                }
                3 => {
                    if let Some((key, value)) = line.trim_end_matches(',').split_once('=') {
                        fields.insert(key, value.trim_matches('"'));
                    }
                }
                _ => {}
            }
        }
        if let Some((name, columns)) = table {
            tables.insert(name, columns);
        }
        Ok(Self { tables })
    }

    /// The columns of a table, by its file name without the extension (case-insensitive).
    #[must_use]
    pub fn table(&self, name: &str) -> Option<&[SchemaColumn]> {
        self.tables
            .get(&name.to_ascii_lowercase())
            .map(Vec::as_slice)
    }

    /// The column layout of a table, for [`crate::DatTable::parse`].
    ///
    /// # Errors
    ///
    /// Returns an error if the schema has no such table.
    pub fn columns(&self, name: &str) -> Result<Vec<DatColumn>, Error> {
        let table = self
            .table(name)
            .ok_or_else(|| Error::NotFound(format!("schema table {name}")))?;
        Ok(table.iter().map(|column| column.column.clone()).collect())
    }

    /// The number of tables.
    #[must_use]
    pub fn table_count(&self) -> usize {
        self.tables.len()
    }
}

fn column_from_fields(fields: &HashMap<&str, &str>) -> Result<SchemaColumn, Error> {
    let field = |key: &str| {
        fields
            .get(key)
            .copied()
            .ok_or_else(|| Error::format(format!("spec column lacks {key}")))
    };
    let type_name = field("type")?;
    let ty = ColumnType::from_spec(type_name)
        .ok_or_else(|| Error::format(format!("unknown spec type {type_name}")))?;
    Ok(SchemaColumn {
        column: DatColumn {
            name: field("name")?.to_owned(),
            ty,
            list: fields.get("list") == Some(&"true"),
        },
        ref_to: fields.get("refTo").copied().unwrap_or_default().to_owned(),
    })
}

#[cfg(test)]
mod tests {
    use super::SpecSchema;
    use crate::dat::ColumnType;

    #[test]
    fn parses_spec_tables() {
        let text = "return {\n\tmods={\n\t\t[1]={\n\t\t\tlist=false,\n\t\t\tname=\"Id\",\n\t\t\t\
            refTo=\"\",\n\t\t\ttype=\"String\",\n\t\t\twidth=150\n\t\t},\n\t\t[2]={\n\t\t\t\
            list=true,\n\t\t\tname=\"Stats\",\n\t\t\trefTo=\"Stats\",\n\t\t\ttype=\"Key\",\n\t\t\t\
            width=150\n\t\t}\n\t},\n\tempty={\n\t},\n}\n";
        let schema = SpecSchema::parse(text);
        let table = schema.as_ref().ok().and_then(|schema| schema.table("Mods"));
        let columns: Vec<_> = table
            .unwrap_or_default()
            .iter()
            .map(|column| {
                (
                    column.column.name.as_str(),
                    column.column.ty,
                    column.column.list,
                )
            })
            .collect();
        assert_eq!(
            columns,
            [
                ("Id", ColumnType::String, false),
                ("Stats", ColumnType::Key, true)
            ]
        );
        assert_eq!(schema.map(|schema| schema.table_count()).ok(), Some(2));
    }
}
