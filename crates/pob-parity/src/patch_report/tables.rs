//! Compares the tables of two exports row by row. Each row has a stable ID, so a moved row is not
//! a change.

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::fs;
use std::path::Path;

use pob_core::Game;
use pob_data_gen::{default_atlas_tree_version, default_tree_version};
use serde_json::{Map, Value};

/// Tables that only place the nodes of a tree.
const IGNORED_TABLES: [&str; 1] = ["groups"];
/// Keys that a patch renumbers, or that repeat other keys (`in_edges` repeats `out_edges`).
const IGNORED: [&str; 8] = [
    "bonded_stat_order",
    "client_build",
    "group_id",
    "in_edges",
    "planner_mod_order",
    "stat_order",
    "timeless_index",
    "upstream_commit",
];
/// Fields that identify a row of a list, by priority. `unique` rows also need `original`.
const ID_FIELDS: [&str; 5] = ["id", "base_id", "unique", "name", "base_name"];
/// Tables with one row for each text of the game. The report gives only the number of changes.
const COUNTED: [&str; 5] = [
    "lines",
    "mod_scalability",
    "reminder_texts",
    "scopes",
    "value_names",
];
/// The most characters of a value in the report.
const VALUE_LEN: usize = 120;

type Rows = BTreeMap<String, Value>;

/// The data files of a game that an export writes, by a short name.
pub(super) struct Files(BTreeMap<&'static str, Value>);

impl Files {
    pub(super) fn read(game: Game, dir: &Path) -> Result<Self, String> {
        let atlas = default_atlas_tree_version(game)
            .ok_or_else(|| format!("{game} has no Atlas tree version"))?;
        let files = [
            ("data", format!("game-data-{game}.json")),
            ("constants", format!("constants-{game}.json")),
            ("keywords", format!("keywords-{game}.json")),
            ("reference", format!("reference-{game}.json")),
            (
                "tree",
                format!("tree-{game}-{}.json", default_tree_version(game)),
            ),
            ("atlas", format!("atlas-{game}-{atlas}.json")),
        ];
        let mut out = BTreeMap::new();
        for (name, file) in files {
            let path = dir.join(file);
            let bytes = fs::read(&path)
                .map_err(|err| format!("failed to read {}: {err}", path.display()))?;
            let value = serde_json::from_slice(&bytes)
                .map_err(|err| format!("invalid JSON in {}: {err}", path.display()))?;
            out.insert(name, value);
        }
        Ok(Self(out))
    }

    #[cfg(test)]
    pub(super) const fn from_values(files: BTreeMap<&'static str, Value>) -> Self {
        Self(files)
    }

    /// The table `key` of the file `file`, or null.
    pub(super) fn table(&self, file: &str, key: &str) -> &Value {
        self.0.get(file).map_or(&Value::Null, |value| &value[key])
    }
}

/// The changed rows of a table.
#[derive(Debug, Default, PartialEq, Eq)]
pub(super) struct Changes {
    pub(super) added: Vec<String>,
    pub(super) removed: Vec<String>,
    /// The changed fields of each changed row, one line for each field path.
    pub(super) changed: BTreeMap<String, Vec<String>>,
}

/// The tables that differ, by `<file>/<key>`.
pub(super) fn changed_tables(old: &Files, new: &Files) -> BTreeMap<String, Changes> {
    let mut out = BTreeMap::new();
    for (file, new_file) in &new.0 {
        let old_tables = tables(old.0.get(file).unwrap_or(&Value::Null));
        let new_tables = tables(new_file);
        for key in old_tables.keys().chain(new_tables.keys()) {
            let name = format!("{file}/{key}");
            if IGNORED.contains(key) || IGNORED_TABLES.contains(key) || out.contains_key(&name) {
                continue;
            }
            let table = |tables: &BTreeMap<&str, &Value>| {
                tables.get(key).map_or_else(Rows::new, |table| rows(table))
            };
            let changes = compare_rows(&table(&old_tables), &table(&new_tables));
            if changes != Changes::default() {
                out.insert(name, changes);
            }
        }
    }
    out
}

/// The top-level tables of a file. The Atlas file nests its nodes in `tree`, the game data nests
/// three tables in `stat_descriptions`, and the reference data nests its categories in `entries`.
fn tables(file: &Value) -> BTreeMap<&str, &Value> {
    let mut out = BTreeMap::new();
    for (key, value) in file.as_object().into_iter().flatten() {
        if matches!(key.as_str(), "tree" | "stat_descriptions" | "entries") {
            out.extend(tables(value));
        } else {
            out.insert(key.as_str(), value);
        }
    }
    out
}

/// The rows of a table by ID. Rows with the same ID get a number.
fn rows(table: &Value) -> Rows {
    match table {
        Value::Array(list) => {
            let mut rows = Rows::new();
            for row in list {
                let field = ID_FIELDS.iter().find(|field| !row[**field].is_null());
                let mut id = plain(field.map_or(row, |field| &row[*field]));
                if field == Some(&"unique") {
                    let _ = write!(id, ": {}", plain(&row["original"]));
                }
                let mut unique = id.clone();
                let mut number = 2;
                while rows.contains_key(&unique) {
                    unique = format!("{id} #{number}");
                    number += 1;
                }
                rows.insert(unique, row.clone());
            }
            rows
        }
        Value::Object(map) => {
            let mut rows = Rows::new();
            for (key, row) in map {
                // A scope of the stat descriptions has a list of descriptions.
                match row["descriptions"].as_array() {
                    Some(descriptions) => rows.extend(
                        descriptions
                            .iter()
                            .map(|row| (format!("{key}: {}", row["stats"]), row.clone())),
                    ),
                    None => {
                        rows.insert(key.clone(), row.clone());
                    }
                }
            }
            rows
        }
        scalar => Rows::from([("value".to_owned(), scalar.clone())]),
    }
}

/// The ID of a row, with its name when the ID is not the name.
fn title(id: &str, row: &Value) -> String {
    match row["name"].as_str() {
        Some(name) if !name.is_empty() && !id.starts_with(name) => format!("{id} ({name})"),
        _ => id.to_owned(),
    }
}

fn compare_rows(old: &Rows, new: &Rows) -> Changes {
    let missing_in = |rows: &Rows, other: &Rows| {
        let rows = rows.iter().filter(|(id, _)| !other.contains_key(*id));
        rows.map(|(id, row)| title(id, row)).collect()
    };
    let mut changes = Changes {
        added: missing_in(new, old),
        removed: missing_in(old, new),
        changed: BTreeMap::new(),
    };
    for (id, new_row) in new {
        let Some(old_row) = old.get(id).filter(|old_row| *old_row != new_row) else {
            continue;
        };
        let mut fields = Fields::default();
        fields.compare("", old_row, new_row);
        let lines = fields.lines();
        if !lines.is_empty() {
            changes.changed.insert(title(id, new_row), lines);
        }
    }
    changes
}

/// The changed values of a row by field path. The path has `[]` for the index of a level and of a
/// long list of numbers, so that a change in all levels of a skill is one entry.
#[derive(Default)]
struct Fields {
    paths: BTreeMap<String, (String, usize)>,
}

impl Fields {
    fn compare(&mut self, path: &str, old: &Value, new: &Value) {
        if old == new {
            return;
        }
        match (old, new) {
            (Value::Object(old), Value::Object(new)) => self.compare_objects(path, old, new),
            (Value::Array(old), Value::Array(new)) if is_compared_by_index(old, new) => {
                let joined = path.ends_with("levels") || old.iter().all(is_scalar);
                for (index, (old, new)) in old.iter().zip(new).enumerate() {
                    let index = if joined {
                        String::new()
                    } else {
                        index.to_string()
                    };
                    self.compare(&format!("{path}[{index}]"), old, new);
                }
            }
            _ => {
                let entry = self.paths.entry(path.to_owned());
                entry.or_insert_with(|| (value_change(old, new), 0)).1 += 1;
            }
        }
    }

    fn compare_objects(&mut self, path: &str, old: &Map<String, Value>, new: &Map<String, Value>) {
        let added = new.keys().filter(|key| !old.contains_key(*key));
        for key in old
            .keys()
            .chain(added)
            .filter(|key| !IGNORED.contains(&key.as_str()))
        {
            let path = if path.is_empty() {
                key.clone()
            } else {
                format!("{path}.{key}")
            };
            let value = |map: &Map<String, Value>| {
                let value = map.get(key).cloned().unwrap_or_default();
                // The order of the links of a tree node has no meaning.
                match value {
                    Value::Array(ids) if key == "out_edges" => {
                        ids.iter().map(ToString::to_string).collect()
                    }
                    value => value,
                }
            };
            let (old, new) = (value(old), value(new));
            if key != "out_edges" || list_change(&old, &new).is_some() {
                self.compare(&path, &old, &new);
            }
        }
    }

    fn lines(self) -> Vec<String> {
        let line = |(path, (text, count)): (String, (String, usize))| {
            let text = if path.is_empty() {
                text
            } else {
                format!("`{path}`: {text}")
            };
            match count {
                1 => text,
                _ => format!("{text} (and {} more)", count - 1),
            }
        };
        self.paths.into_iter().map(line).collect()
    }
}

/// Whether the entries of two lists with the same length are compared one by one: entries with
/// fields, and the numbers of a list that is too long to show.
fn is_compared_by_index(old: &[Value], new: &[Value]) -> bool {
    let mut entries = old.iter().chain(new);
    old.len() == new.len()
        && (entries.any(|item| !is_scalar(item))
            || (old.iter().chain(new).all(Value::is_number)
                && Value::from(new).to_string().len() > VALUE_LEN))
}

fn value_change(old: &Value, new: &Value) -> String {
    if let (Some(old), Some(new)) = (old.as_str(), new.as_str())
        && (old.contains('\n') || new.contains('\n'))
        && let Some(change) = list_change(&old.lines().collect(), &new.lines().collect())
    {
        return change;
    }
    list_change(old, new).unwrap_or_else(|| {
        let (old, new) = (old.to_string(), new.to_string());
        let start = change_start(&old, &new);
        format!("{} → {}", shorten(&old, start), shorten(&new, start))
    })
}

/// Where the shown part of two texts starts: at the start, or shortly before the first difference
/// if that is not in the shown part.
fn change_start(old: &str, new: &str) -> usize {
    let same = old.chars().zip(new.chars()).take_while(|(a, b)| a == b);
    let same = same.count();
    if same < VALUE_LEN * 3 / 4 {
        0
    } else {
        same - VALUE_LEN / 4
    }
}

/// The entries that only one of two lists has. `None` for lists of numbers, where the position of
/// a value matters, and for lists with the same entries.
fn list_change(old: &Value, new: &Value) -> Option<String> {
    let (old, new) = (old.as_array()?, new.as_array()?);
    if old.iter().chain(new).any(Value::is_number) {
        return None;
    }
    let only_in = |sign: &str, list: &[Value], other: &[Value]| -> Vec<String> {
        let entries = list.iter().filter(|item| !other.contains(item));
        entries
            .map(|item| format!("{sign} {}", short(item)))
            .collect()
    };
    let mut entries = only_in("−", old, new);
    entries.extend(only_in("+", new, old));
    (!entries.is_empty()).then(|| entries.join(", "))
}

fn is_scalar(value: &Value) -> bool {
    !value.is_array() && !value.is_object()
}

/// The text of a value, without the quotes of a string.
fn plain(value: &Value) -> String {
    value
        .as_str()
        .map_or_else(|| value.to_string(), str::to_owned)
}

fn short(value: &Value) -> String {
    shorten(&value.to_string(), 0)
}

/// At most [`VALUE_LEN`] characters of `text` from the character `start`.
fn shorten(text: &str, start: usize) -> String {
    let mut out = String::from(if start > 0 { "…" } else { "" });
    out.extend(text.chars().skip(start).take(VALUE_LEN));
    if text.chars().count() > start + VALUE_LEN {
        out.push('…');
    }
    out
}

pub(super) fn render_table(out: &mut String, name: &str, changes: &Changes) {
    let _ = writeln!(
        out,
        "\n### `{name}`: {} added, {} removed, {} changed\n",
        changes.added.len(),
        changes.removed.len(),
        changes.changed.len()
    );
    if COUNTED.iter().any(|table| name.ends_with(table)) {
        return;
    }
    for (title, ids) in [("Added", &changes.added), ("Removed", &changes.removed)] {
        for id in ids {
            let _ = writeln!(out, "- {title}: {id}");
        }
    }
    for (id, fields) in &changes.changed {
        let _ = writeln!(out, "- Changed: {id}");
        for field in fields {
            let _ = writeln!(out, "  - {field}");
        }
    }
}

#[cfg(test)]
mod tests;
