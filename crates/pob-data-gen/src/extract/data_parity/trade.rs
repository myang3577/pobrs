//! Data parity for trade search data (`Data/QueryMods.lua`, `PearlOfTsoatha`, and
//! `Data/TradeSiteStats.lua` pseudo stats).
//!
//! Compares generated query mods with upstream by stable identity (ignoring `PoE` 1 `statOrder`
//! renumbering across client patches) against a shrink-only ledger.

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use pob_core::Game;
use serde_json::{Value, json};

use super::compare::{ItemDiff, Rows, compare_json_rows_with};
use super::{DataParityReport, check_table_parity};
use crate::extract::data_files::trade::TradeExport;
use crate::extract::pins::ExtractedTable;

/// Reads a `trade-<game>.json` file for parity comparison.
pub(in crate::extract) fn read_trade_export(path: &Path) -> Result<TradeExport, String> {
    let bytes =
        fs::read(path).map_err(|err| format!("failed to read {}: {err}", path.display()))?;
    serde_json::from_slice(&bytes)
        .map_err(|err| format!("invalid trade JSON in {}: {err}", path.display()))
}

/// Compares `extracted` and `upstream` trade query mods and pseudo stats by stable identity
/// against the ledger in `ledger_root`.
pub(in crate::extract) fn check_trade_parity(
    game: Game,
    extracted: &TradeExport,
    upstream: &TradeExport,
    ledger_root: &Path,
    repository: Option<&Path>,
) -> Result<DataParityReport, String> {
    let ext_rows = project_rows(game, extracted)?;
    let up_rows = project_rows(game, upstream)?;
    let diffs = compare_trade_rows(&ext_rows, &up_rows);
    check_table_parity(
        game,
        ExtractedTable::Trade,
        [ext_rows.len(), up_rows.len()],
        diffs,
        ledger_root,
        repository,
    )
}

/// Projects `query_mods` and `pseudo_stats` into stable-identity JSON rows.
///
/// - `PoE` 1 query mods (other than `PearlOfTsoatha`) strip the volatile leading `<statOrder>_`
///   prefix and key by `{group}/{mod_group}/{trade_id}`.
/// - `PoE` 1 `PearlOfTsoatha` and all `PoE` 2 query mods already use stable keys (`{group}/{key}`).
/// - `pseudo_stats` key by `pseudo_stats/{id}`.
pub(super) fn project_rows(game: Game, export: &TradeExport) -> Result<Rows, String> {
    let prefix = format!("{game}/{}", ExtractedTable::Trade.as_str());
    let mut rows = Rows::new();
    for (group, entries) in &export.query_mods {
        for (key, entry) in entries {
            let row_id = if game == Game::Poe1 && group != "PearlOfTsoatha" {
                let mod_group = key.split_once('_').map_or(key.as_str(), |(_, rest)| rest);
                format!("{prefix}/query_mods/{group}/{mod_group}/{}", entry.trade_id)
            } else {
                format!("{prefix}/query_mods/{group}/{key}")
            };
            let mut val = serde_json::to_value(entry)
                .map_err(|err| format!("failed to encode {row_id}: {err}"))?;
            val.sort_all_objects();
            if rows.insert(row_id.clone(), val).is_some() {
                return Err(format!("duplicate stable trade parity key '{row_id}'"));
            }
        }
    }
    for stat in &export.pseudo_stats {
        let row_id = format!("{prefix}/pseudo_stats/{}", stat.id);
        rows.insert(row_id, json!({ "text": stat.text }));
    }
    Ok(rows)
}

pub(super) fn compare_trade_rows(extracted: &Rows, upstream: &Rows) -> BTreeMap<String, ItemDiff> {
    compare_json_rows_with(extracted, upstream, |_, ext, up| match (ext, up) {
        (Some(a), Some(b)) => json_values_equal(a, b),
        (None, None) => true,
        _ => false,
    })
}

fn json_values_equal(left: &Value, right: &Value) -> bool {
    const EPSILON: f64 = 1e-12;
    match (left, right) {
        (Value::Number(a), Value::Number(b)) => {
            a == b
                || a.as_f64()
                    .zip(b.as_f64())
                    .is_some_and(|(x, y)| (x - y).abs() <= EPSILON * x.abs().max(y.abs()).max(1.0))
        }
        (Value::Array(a), Value::Array(b)) => {
            a.len() == b.len() && a.iter().zip(b).all(|(x, y)| json_values_equal(x, y))
        }
        (Value::Object(a), Value::Object(b)) => {
            a.len() == b.len()
                && a.iter()
                    .all(|(k, v)| b.get(k).is_some_and(|bv| json_values_equal(v, bv)))
        }
        _ => left == right,
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use pob_core::Game;

    use super::*;
    use crate::extract::data_files::trade::QueryModEntry;
    use crate::extract::data_files::trade::api::TradeSiteStat;

    fn sample_export(game: Game, key: &str, max_val: f64, pseudo_text: &str) -> TradeExport {
        let entry = QueryModEntry {
            trade_id: "explicit.stat_12345".to_owned(),
            text: "+# to maximum Life".to_owned(),
            sign: None,
            inverse_key: None,
            invert_on_negative: false,
            use_positive_sign: false,
            override_line: None,
            override_singular: None,
            override_plural: None,
            ranges: BTreeMap::from([("Ring".to_owned(), [10.0, max_val])]),
        };
        TradeExport {
            game,
            upstream_commit: "abc".to_owned(),
            query_mods: BTreeMap::from([(
                "Explicit".to_owned(),
                BTreeMap::from([(key.to_owned(), entry)]),
            )]),
            pseudo_stats: vec![TradeSiteStat {
                id: "pseudo.pseudo_total_life".to_owned(),
                text: pseudo_text.to_owned(),
            }],
            currency_names: BTreeMap::new(),
        }
    }

    #[test]
    fn poe1_ignores_stat_order_renumbering_and_flags_real_range_diffs() -> Result<(), String> {
        let extracted = sample_export(Game::Poe1, "10050_IncreasedLife", 80.0, "+# total Life");
        let upstream = sample_export(Game::Poe1, "9900_IncreasedLife", 80.0, "+# total Life");
        let diffs = compare_trade_rows(
            &project_rows(Game::Poe1, &extracted)?,
            &project_rows(Game::Poe1, &upstream)?,
        );
        assert!(diffs.is_empty());

        let changed = sample_export(Game::Poe1, "10050_IncreasedLife", 89.0, "+# total Life");
        let diffs = compare_trade_rows(
            &project_rows(Game::Poe1, &changed)?,
            &project_rows(Game::Poe1, &upstream)?,
        );
        assert_eq!(diffs.len(), 1);
        assert!(
            diffs.contains_key("poe1/trade/query_mods/Explicit/IncreasedLife/explicit.stat_12345")
        );
        Ok(())
    }
}
