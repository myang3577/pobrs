//! Match base items by metadata path and compare the matched rows.

mod fields;
#[cfg(feature = "game-files")]
mod rows;
#[cfg(test)]
mod tests;

use std::collections::{BTreeMap, BTreeSet};

use pob_core::Game;
use serde::Serialize;
use serde_json::{Value, json};

use crate::game_data::BaseItemDef;

use fields::diff_base_fields;
#[cfg(all(test, feature = "game-files"))]
pub(in crate::extract::data_parity) use rows::diff_json_fields;
#[cfg(feature = "game-files")]
pub(in crate::extract::data_parity) use rows::{Rows, compare_json_rows, compare_json_rows_with};
#[cfg(test)]
pub(super) use tests::test_ring_base;

/// Path of each changed field and its values in extracted and upstream data, in that order.
/// A missing or extra item has a `row` field with the full row and null on the missing side.
pub type FieldDiffs = BTreeMap<String, [Value; 2]>;

/// All differences for one item ID.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ItemDiff {
    /// Whether the item is missing from extracted, extra in extracted, or changed in fields.
    pub kind: String,
    /// Field values that differ.
    pub fields: FieldDiffs,
}

/// Compares extracted and upstream base items, keyed by game, table, and metadata path.
/// Shared metadata paths in `PoE` 1 include the display name to identify each alias.
///
/// # Errors
///
/// Returns an error if a row lacks an ID or if multiple rows share a comparison key.
pub fn compare_bases(
    game: Game,
    extracted: &[BaseItemDef],
    upstream: &[BaseItemDef],
) -> Result<BTreeMap<String, ItemDiff>, String> {
    let mut aliases = BTreeSet::new();
    if game == Game::Poe1 {
        for bases in [extracted, upstream] {
            let mut seen = BTreeSet::new();
            for id in bases.iter().filter_map(|base| base.base_id.as_deref()) {
                if !seen.insert(id) {
                    aliases.insert(id);
                }
            }
        }
    }

    let extracted = index_bases(game, extracted, &aliases)?;
    let upstream = index_bases(game, upstream, &aliases)?;
    let ids: BTreeSet<_> = extracted.keys().chain(upstream.keys()).collect();
    let mut diffs = BTreeMap::new();
    for id in ids {
        let (kind, fields) = match (extracted.get(id), upstream.get(id)) {
            (Some(ext), Some(up)) => ("field_mismatch", diff_base_fields(ext, up)),
            (None, Some(up)) => (
                "missing_in_extracted",
                FieldDiffs::from([("row".to_owned(), [Value::Null, json!(up)])]),
            ),
            (Some(ext), None) => (
                "extra_in_extracted",
                FieldDiffs::from([("row".to_owned(), [json!(ext), Value::Null])]),
            ),
            (None, None) => continue,
        };
        if !fields.is_empty() {
            diffs.insert(
                id.clone(),
                ItemDiff {
                    kind: kind.to_owned(),
                    fields,
                },
            );
        }
    }
    Ok(diffs)
}

fn index_bases<'a>(
    game: Game,
    bases: &'a [BaseItemDef],
    aliases: &BTreeSet<&str>,
) -> Result<BTreeMap<String, &'a BaseItemDef>, String> {
    let mut index = BTreeMap::new();
    for base in bases {
        let metadata = base
            .base_id
            .as_deref()
            .filter(|id| !id.is_empty())
            .ok_or_else(|| format!("{game} base '{}' has no metadata path", base.name))?;
        let id = if aliases.contains(metadata) {
            format!("{game}/bases/{metadata} [{}]", base.name)
        } else {
            format!("{game}/bases/{metadata}")
        };
        if index.insert(id.clone(), base).is_some() {
            return Err(format!("duplicate base {id}"));
        }
    }
    Ok(index)
}
