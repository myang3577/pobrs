//! Generic field-by-field row comparison for JSON-projected game data tables.

use std::collections::{BTreeMap, BTreeSet};

use serde_json::Value;

use super::{FieldDiffs, ItemDiff};

/// JSON rows by ledger entry ID.
pub(in crate::extract::data_parity) type Rows = BTreeMap<String, Value>;

/// Compares two maps of `id -> JSON object` field by field using exact JSON equality.
#[must_use]
pub(in crate::extract::data_parity) fn compare_json_rows(
    extracted: &Rows,
    upstream: &Rows,
) -> BTreeMap<String, ItemDiff> {
    compare_json_rows_with(extracted, upstream, |_, ext, up| ext == up)
}

/// Compares two maps of `id -> JSON object` field by field, using `field_equal` to decide
/// whether a field's extracted and upstream values match.
#[must_use]
pub(in crate::extract::data_parity) fn compare_json_rows_with(
    extracted: &Rows,
    upstream: &Rows,
    field_equal: impl Fn(&str, Option<&Value>, Option<&Value>) -> bool,
) -> BTreeMap<String, ItemDiff> {
    let ids: BTreeSet<_> = extracted.keys().chain(upstream.keys()).collect();
    ids.into_iter()
        .filter_map(|id| {
            let (kind, fields) = match (extracted.get(id), upstream.get(id)) {
                (Some(ext), Some(up)) => {
                    ("field_mismatch", diff_json_fields(ext, up, &field_equal))
                }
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

pub(in crate::extract::data_parity) fn diff_json_fields(
    extracted: &Value,
    upstream: &Value,
    field_equal: impl Fn(&str, Option<&Value>, Option<&Value>) -> bool,
) -> FieldDiffs {
    let (Some(ext_obj), Some(up_obj)) = (extracted.as_object(), upstream.as_object()) else {
        return if extracted == upstream {
            FieldDiffs::new()
        } else {
            row_diff(extracted.clone(), upstream.clone())
        };
    };
    let keys: BTreeSet<_> = ext_obj.keys().chain(up_obj.keys()).collect();
    keys.into_iter()
        .filter_map(|key| {
            let ext = ext_obj.get(key);
            let up = up_obj.get(key);
            (!field_equal(key, ext, up)).then(|| {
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
