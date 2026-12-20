//! Compares two tables of JSON rows by row ID and top-level field.

use std::collections::{BTreeMap, BTreeSet};

use serde_json::Value;

use super::{FieldDiffs, ItemDiff};

/// JSON rows by ledger entry ID.
pub(in crate::extract::data_parity) type Rows = BTreeMap<String, Value>;

/// The rows that differ. `equivalent(field, extracted, upstream)` tells whether two different
/// values of a field are the same for `pobrs`.
pub(in crate::extract::data_parity) fn compare_rows(
    extracted: &Rows,
    upstream: &Rows,
    equivalent: impl Fn(&str, &Value, &Value) -> bool,
) -> BTreeMap<String, ItemDiff> {
    let ids: BTreeSet<_> = extracted.keys().chain(upstream.keys()).collect();
    ids.into_iter()
        .filter_map(|id| {
            let (kind, fields) = match (extracted.get(id), upstream.get(id)) {
                (Some(ext), Some(up)) => ("field_mismatch", diff_fields(ext, up, &equivalent)),
                (None, Some(up)) => ("missing_in_extracted", row_diff(Value::Null, up.clone())),
                (Some(ext), None) => ("extra_in_extracted", row_diff(ext.clone(), Value::Null)),
                (None, None) => return None,
            };
            (!fields.is_empty()).then(|| {
                (
                    id.clone(),
                    ItemDiff {
                        kind: kind.to_owned(),
                        fields,
                    },
                )
            })
        })
        .collect()
}

fn row_diff(extracted: Value, upstream: Value) -> FieldDiffs {
    FieldDiffs::from([("row".to_owned(), [extracted, upstream])])
}

fn diff_fields(
    extracted: &Value,
    upstream: &Value,
    equivalent: &impl Fn(&str, &Value, &Value) -> bool,
) -> FieldDiffs {
    let (Some(extracted_fields), Some(upstream_fields)) =
        (extracted.as_object(), upstream.as_object())
    else {
        return row_diff(extracted.clone(), upstream.clone());
    };
    let keys: BTreeSet<_> = extracted_fields
        .keys()
        .chain(upstream_fields.keys())
        .collect();
    keys.into_iter()
        .filter_map(|key| {
            let ext = extracted_fields.get(key);
            let up = upstream_fields.get(key);
            let same = ext == up
                || ext
                    .zip(up)
                    .is_some_and(|(ext, up)| equivalent(key, ext, up));
            (!same).then(|| {
                (
                    key.clone(),
                    [
                        ext.cloned().unwrap_or(Value::Null),
                        up.cloned().unwrap_or(Value::Null),
                    ],
                )
            })
        })
        .collect()
}
