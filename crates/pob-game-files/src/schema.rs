//! `.datc64` table layouts.
//!
//! Runtime extraction loads vendored JSON layouts via [`SpecSchema::from_json`] without reading
//! upstream Lua. At sync time, [`SpecSchema::parse_lua`] converts upstream Path of Building
//! `src/Export/spec.lua` (MIT) into that JSON representation via [`SpecSchema::to_json`].

use std::collections::{BTreeMap, HashMap};
use std::fmt::Write as _;

use serde::{Deserialize, Serialize};

use crate::dat::{ColumnType, DatColumn};
use crate::error::Error;

/// One column of a `.datc64` table layout.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SchemaColumn {
    /// The column layout.
    pub column: DatColumn,
    /// The table that a key column refers to, or empty.
    pub ref_to: String,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct JsonColumn {
    #[serde(default, skip_serializing_if = "String::is_empty")]
    name: String,
    #[serde(rename = "type")]
    ty: ColumnType,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    list: bool,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    ref_to: String,
}

impl From<&SchemaColumn> for JsonColumn {
    fn from(col: &SchemaColumn) -> Self {
        Self {
            name: col.column.name.clone(),
            ty: col.column.ty,
            list: col.column.list,
            ref_to: col.ref_to.clone(),
        }
    }
}

impl From<JsonColumn> for SchemaColumn {
    fn from(col: JsonColumn) -> Self {
        Self {
            column: DatColumn {
                name: col.name,
                ty: col.ty,
                list: col.list,
            },
            ref_to: col.ref_to,
        }
    }
}

/// Layouts of `.datc64` tables keyed by lowercase table name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SpecSchema {
    tables: BTreeMap<String, Vec<SchemaColumn>>,
}

impl SpecSchema {
    /// Parses a vendored JSON schema written by [`Self::to_json`].
    ///
    /// # Errors
    ///
    /// Returns an error if the JSON is malformed or contains an unknown column type.
    pub fn from_json(text: &str) -> Result<Self, Error> {
        let raw: BTreeMap<String, Vec<JsonColumn>> = serde_json::from_str(text)
            .map_err(|err| Error::format(format!("invalid schema JSON: {err}")))?;
        let tables = raw
            .into_iter()
            .map(|(name, cols)| {
                (
                    name.to_ascii_lowercase(),
                    cols.into_iter().map(SchemaColumn::from).collect(),
                )
            })
            .collect();
        Ok(Self { tables })
    }

    /// Encodes the schema as deterministic JSON with one table per line, sorted by table name.
    ///
    /// # Errors
    ///
    /// Returns an error if JSON serialization fails.
    pub fn to_json(&self) -> Result<String, Error> {
        let mut out = String::from("{\n");
        let len = self.tables.len();
        for (idx, (name, cols)) in self.tables.iter().enumerate() {
            let encoded_name = serde_json::to_string(name)
                .map_err(|err| Error::format(format!("failed to encode table {name}: {err}")))?;
            let json_cols: Vec<JsonColumn> = cols.iter().map(JsonColumn::from).collect();
            let encoded_cols = serde_json::to_string(&json_cols).map_err(|err| {
                Error::format(format!("failed to encode columns of {name}: {err}"))
            })?;
            let comma = if idx + 1 < len { "," } else { "" };
            let _ = writeln!(out, "  {encoded_name}: {encoded_cols}{comma}");
        }
        out.push_str("}\n");
        Ok(out)
    }

    /// Parses the text of upstream `src/Export/spec.lua` for sync-time conversion to JSON.
    ///
    /// # Errors
    ///
    /// Returns an error if a column has an unknown type or lacks a required field.
    pub fn parse_lua(text: &str) -> Result<Self, Error> {
        let mut tables = BTreeMap::new();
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
                    table = Some((line.trim_end_matches("={").to_ascii_lowercase(), Vec::new()));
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

    /// Builds a schema directly from table names and column slices (useful in tests).
    #[must_use]
    pub fn from_tables(tables: &[(&str, &[DatColumn])]) -> Self {
        let map = tables
            .iter()
            .map(|(name, cols)| {
                let schema_cols = cols
                    .iter()
                    .map(|column| SchemaColumn {
                        column: column.clone(),
                        ref_to: String::new(),
                    })
                    .collect();
                (name.to_ascii_lowercase(), schema_cols)
            })
            .collect();
        Self { tables: map }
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

    /// The total number of columns across all tables.
    #[must_use]
    pub fn column_count(&self) -> usize {
        self.tables.values().map(Vec::len).sum()
    }

    /// Sorted lowercase names of all tables in the schema.
    pub fn table_names(&self) -> impl Iterator<Item = &str> {
        self.tables.keys().map(String::as_str)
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
    fn parses_spec_lua_and_round_trips_json() -> Result<(), crate::Error> {
        let text = "return {\n\tmods={\n\t\t[1]={\n\t\t\tlist=false,\n\t\t\tname=\"Id\",\n\t\t\t\
            refTo=\"\",\n\t\t\ttype=\"String\",\n\t\t\twidth=150\n\t\t},\n\t\t[2]={\n\t\t\t\
            list=true,\n\t\t\tname=\"Stats\",\n\t\t\trefTo=\"Stats\",\n\t\t\ttype=\"Key\",\n\t\t\t\
            width=150\n\t\t}\n\t},\n\tempty={\n\t},\n}\n";
        let schema = SpecSchema::parse_lua(text)?;
        assert_eq!(schema.table_count(), 2);
        assert_eq!(schema.column_count(), 2);

        let json = schema.to_json()?;
        let reloaded = SpecSchema::from_json(&json)?;
        assert_eq!(reloaded, schema);

        let table = reloaded.table("Mods").unwrap_or_default();
        let columns: Vec<_> = table
            .iter()
            .map(|column| {
                (
                    column.column.name.as_str(),
                    column.column.ty,
                    column.column.list,
                    column.ref_to.as_str(),
                )
            })
            .collect();
        assert_eq!(
            columns,
            [
                ("Id", ColumnType::String, false, ""),
                ("Stats", ColumnType::Key, true, "Stats"),
            ]
        );
        Ok(())
    }

    #[test]
    fn rejects_invalid_json_schema() {
        assert!(SpecSchema::from_json("not json").is_err());
        assert!(SpecSchema::from_json(r#"{"mods":[{"type":"Unknown"}]}"#).is_err());
        assert!(SpecSchema::from_json(r#"{"mods":[{"type":"Int","extra":1}]}"#).is_err());
    }
}
