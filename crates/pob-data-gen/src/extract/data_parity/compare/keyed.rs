//! Keyed comparison of typed rows, with a field diff function for each table.

use std::collections::{BTreeMap, BTreeSet};

use serde::Serialize;
use serde_json::{Value, json};

use super::{FieldDiffs, ItemDiff};

/// Compares two maps of typed rows keyed by ledger entry ID, calling `diff_row` for each matched
/// pair and emitting `missing_in_extracted` / `extra_in_extracted` for unmatched IDs.
pub(in crate::extract::data_parity) fn compare_keyed_rows<T: Serialize>(
    extracted: &BTreeMap<String, T>,
    upstream: &BTreeMap<String, T>,
    diff_row: impl Fn(&T, &T) -> FieldDiffs,
) -> BTreeMap<String, ItemDiff> {
    let ids: BTreeSet<&String> = extracted.keys().chain(upstream.keys()).collect();
    let mut diffs = BTreeMap::new();
    for id in ids {
        let (kind, fields) = match (extracted.get(id), upstream.get(id)) {
            (Some(ext), Some(up)) => ("field_mismatch", diff_row(ext, up)),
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
    diffs
}

/// Inserts a field diff when `ext != up`.
#[cfg(feature = "game-files")]
pub(in crate::extract::data_parity) fn push_diff_eq<T: PartialEq + Serialize>(
    diffs: &mut FieldDiffs,
    field: &str,
    ext: &T,
    up: &T,
) {
    if ext != up {
        diffs.insert(field.to_owned(), [json!(ext), json!(up)]);
    }
}
