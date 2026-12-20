//! Compares modifier pool rows and per-line scaling rules with their upstream exports.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use pob_core::Game;
use serde::Deserialize;
use serde_json::Value;

use super::compare::{FieldDiffs, ItemDiff};
use super::{DataParityReport, check_table_parity};
use crate::extract::pins::ExtractedTable;

type Rows = BTreeMap<String, Value>;

#[derive(Deserialize)]
pub(in crate::extract) struct ModsTable {
    pools: BTreeMap<String, Rows>,
    scalability: Rows,
}

impl ModsTable {
    fn rows(self, game: Game) -> Rows {
        let mut rows = Rows::new();
        for (pool, entries) in self.pools {
            for (id, row) in entries {
                rows.insert(format!("{game}/mods/{pool}/{id}"), row);
            }
        }
        for (line, rules) in self.scalability {
            let line: String = line.chars().flat_map(char::escape_debug).collect();
            rows.insert(
                format!("{game}/mods/scalability/{line}"),
                Value::Object([("values".to_owned(), rules)].into_iter().collect()),
            );
        }
        rows
    }
}

pub(in crate::extract) fn check_mods_parity(
    game: Game,
    extracted: ModsTable,
    upstream: ModsTable,
    ledger_root: &Path,
    repository: &Path,
) -> Result<DataParityReport, String> {
    let extracted = extracted.rows(game);
    let upstream = upstream.rows(game);
    let diffs = compare_rows(&extracted, &upstream);
    check_table_parity(
        game,
        ExtractedTable::Mods,
        [extracted.len(), upstream.len()],
        diffs,
        ledger_root,
        Some(repository),
    )
}

pub(super) fn compare_rows(extracted: &Rows, upstream: &Rows) -> BTreeMap<String, ItemDiff> {
    let ids: BTreeSet<_> = extracted.keys().chain(upstream.keys()).collect();
    ids.into_iter()
        .filter_map(|id| {
            let (kind, fields) = match (extracted.get(id), upstream.get(id)) {
                (Some(ext), Some(up)) => ("field_mismatch", diff_fields(ext, up)),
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

fn diff_fields(extracted: &Value, upstream: &Value) -> FieldDiffs {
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
            let equivalent = ext == up || key == "statOrder" && equal_order(ext, up);
            (!equivalent).then(|| {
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

fn equal_order(extracted: Option<&Value>, upstream: Option<&Value>) -> bool {
    let (Some(ext), Some(up)) = (
        extracted.and_then(Value::as_array),
        upstream.and_then(Value::as_array),
    ) else {
        return false;
    };
    ext.len() == up.len()
        && ext
            .iter()
            .zip(up)
            .all(|(a, b)| a.is_number() && b.is_number() && a.as_f64() == b.as_f64())
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn compares_fields_by_pool_and_mod_id() {
        let game = Game::Poe2;
        let parsed = |level| {
            serde_json::from_value::<ModsTable>(json!({
                "pools": {"ModFlask": {"FlaskRecovery1": {"level": level, "statOrder": [2.0]}}},
                "scalability": {}
            }))
            .map(|table| table.rows(game))
        };
        let compare =
            || -> Result<_, serde_json::Error> { Ok(compare_rows(&parsed(8)?, &parsed(9)?)) };
        let diffs = compare().unwrap_or_default();
        assert_eq!(diffs.len(), 1);
        assert_eq!(
            diffs["poe2/mods/ModFlask/FlaskRecovery1"].fields,
            FieldDiffs::from([("level".to_owned(), [json!(8), json!(9)])]),
        );
        assert!(diff_fields(&json!({"statOrder": [2.0]}), &json!({"statOrder": [2]})).is_empty());
    }
}
