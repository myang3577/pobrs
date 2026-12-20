//! Compares modifier pool rows and per-line scaling rules with their upstream exports.

mod stat_order;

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

const STAT_ORDER: &str = "statOrder";

pub(super) fn compare_rows(extracted: &Rows, upstream: &Rows) -> BTreeMap<String, ItemDiff> {
    let ids: BTreeSet<_> = extracted.keys().chain(upstream.keys()).collect();
    let mut diffs: BTreeMap<String, ItemDiff> = ids
        .into_iter()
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
        .collect();
    let orders: Vec<_> = extracted
        .iter()
        .filter_map(|(id, ext)| {
            Some((
                id.as_str(),
                ext.get(STAT_ORDER)?,
                upstream.get(id)?.get(STAT_ORDER)?,
            ))
        })
        .collect();
    let breaks = stat_order::renumbering_breaks(orders.iter().copied());
    for (id, ext, up) in orders {
        if breaks.contains(id) {
            diffs
                .entry(id.to_owned())
                .or_insert_with(|| ItemDiff {
                    kind: "field_mismatch".to_owned(),
                    fields: FieldDiffs::new(),
                })
                .fields
                .insert(STAT_ORDER.to_owned(), [ext.clone(), up.clone()]);
        }
    }
    diffs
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
            let equivalent = ext == up
                || key == STAT_ORDER
                    && ext
                        .zip(up)
                        .is_some_and(|(ext, up)| stat_order::same_line_ranks(ext, up));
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

    #[test]
    fn reports_stat_order_that_breaks_the_renumbering() {
        let row = |order: Value| json!({"statOrder": order});
        let rows = |orders: [Value; 4]| -> Rows {
            ["A", "B", "C", "D"]
                .into_iter()
                .zip(orders)
                .map(|(id, order)| (id.to_owned(), row(order)))
                .collect()
        };
        let extracted = rows([json!([5.0]), json!([5.0]), json!([8.0]), json!([4.0, 3.0])]);
        let upstream = rows([json!([6]), json!([6]), json!([6]), json!([3, 4])]);
        let diffs = compare_rows(&extracted, &upstream);
        let order_diff =
            |ext: Value, up: Value| FieldDiffs::from([(STAT_ORDER.to_owned(), [ext, up])]);
        assert_eq!(
            diffs
                .into_iter()
                .map(|(id, diff)| (id, diff.fields))
                .collect::<Vec<_>>(),
            [
                ("C".to_owned(), order_diff(json!([8.0]), json!([6]))),
                ("D".to_owned(), order_diff(json!([4.0, 3.0]), json!([3, 4]))),
            ],
        );
    }
}
