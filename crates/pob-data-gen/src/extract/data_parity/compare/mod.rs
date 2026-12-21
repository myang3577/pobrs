//! Match base items by metadata path and compare the matched rows.

mod fields;
#[cfg(feature = "game-files")]
pub(super) mod json_files;
pub(in crate::extract::data_parity) mod keyed;
#[cfg(feature = "game-files")]
mod rows;
#[cfg(test)]
mod tests;

use std::collections::{BTreeMap, BTreeSet};

use pob_core::Game;
use serde::Serialize;
use serde_json::Value;

use crate::game_data::BaseItemDef;

use fields::diff_base_fields;
use keyed::compare_keyed_rows;
#[cfg(all(test, feature = "game-files"))]
pub(in crate::extract::data_parity) use rows::diff_json_fields;
#[cfg(feature = "game-files")]
pub(in crate::extract::data_parity) use rows::{Rows, compare_json_rows, compare_json_rows_with};
#[cfg(test)]
pub(in crate::extract) use tests::test_ring_base;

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

/// Compares two JSON row maps with a relative floating-point tolerance `epsilon`.
#[cfg(feature = "game-files")]
pub(in crate::extract::data_parity) fn compare_json_rows_approx(
    extracted: &Rows,
    upstream: &Rows,
    epsilon: f64,
) -> BTreeMap<String, ItemDiff> {
    compare_json_rows_with(extracted, upstream, |_, ext, up| match (ext, up) {
        (Some(a), Some(b)) => json_values_equal(a, b, epsilon),
        (None, None) => true,
        _ => false,
    })
}

/// Compares two JSON values with a relative floating-point tolerance `epsilon`.
#[cfg(feature = "game-files")]
fn json_values_equal(left: &Value, right: &Value, epsilon: f64) -> bool {
    match (left, right) {
        (Value::Number(a), Value::Number(b)) => {
            a == b
                || a.as_f64()
                    .zip(b.as_f64())
                    .is_some_and(|(x, y)| (x - y).abs() <= epsilon * x.abs().max(y.abs()).max(1.0))
        }
        (Value::Array(a), Value::Array(b)) => {
            a.len() == b.len()
                && a.iter()
                    .zip(b)
                    .all(|(x, y)| json_values_equal(x, y, epsilon))
        }
        (Value::Object(a), Value::Object(b)) => {
            a.len() == b.len()
                && a.iter()
                    .all(|(k, v)| b.get(k).is_some_and(|bv| json_values_equal(v, bv, epsilon)))
        }
        _ => left == right,
    }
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
    Ok(compare_keyed_rows(&extracted, &upstream, |ext, up| {
        diff_base_fields(ext, up)
    }))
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
