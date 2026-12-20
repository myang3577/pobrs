//! Compares modifier pool rows and per-line scaling rules with their upstream exports.

use std::collections::BTreeMap;
use std::path::Path;

use pob_core::Game;
use serde::Deserialize;
use serde_json::Value;

use super::compare::{ItemDiff, compare_json_rows_with};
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

fn compare_rows(extracted: &Rows, upstream: &Rows) -> BTreeMap<String, ItemDiff> {
    compare_json_rows_with(extracted, upstream, mod_field_equal)
}

fn mod_field_equal(key: &str, ext: Option<&Value>, up: Option<&Value>) -> bool {
    ext == up || key == "statOrder" && equal_order(ext, up)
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
    use crate::extract::data_parity::compare::{FieldDiffs, diff_json_fields};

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
        assert!(
            diff_json_fields(
                &json!({"statOrder": [2.0]}),
                &json!({"statOrder": [2]}),
                mod_field_equal,
            )
            .is_empty()
        );
    }
}
