//! Data parity checks for small extracted tables (`costs`, `flavour_text`, `essence`,
//! `liquid_emotions`).

use std::collections::{BTreeMap, HashMap};
use std::path::Path;

use pob_core::Game;
use serde_json::{Value, json};

use super::compare::compare_json_rows;
use super::{DataParityReport, check_table_parity};
use crate::extract::pins::ExtractedTable;
use crate::game_data::{CostDef, FlavourTextDef};

/// Compares extracted and upstream skill costs by resource name, including list order.
///
/// # Errors
///
/// Returns an error if duplicate resource names appear, the ledger is invalid, or Git fails.
pub(in crate::extract) fn check_costs_parity(
    game: Game,
    extracted: &[CostDef],
    upstream: &[CostDef],
    ledger_root: &Path,
    repository: Option<&Path>,
) -> Result<DataParityReport, String> {
    let ext_rows = index_costs(game, extracted)?;
    let up_rows = index_costs(game, upstream)?;
    let diffs = compare_json_rows(&ext_rows, &up_rows);
    check_table_parity(
        game,
        ExtractedTable::Costs,
        [extracted.len(), upstream.len()],
        diffs,
        ledger_root,
        repository,
    )
}

fn index_costs(game: Game, costs: &[CostDef]) -> Result<BTreeMap<String, Value>, String> {
    let mut rows = BTreeMap::new();
    for (index, cost) in costs.iter().enumerate() {
        let id = format!("{game}/costs/{}", cost.resource);
        let value = json!({
            "index": index,
            "text": cost.text,
            "divisor": cost.divisor,
        });
        if rows.insert(id.clone(), value).is_some() {
            return Err(format!("duplicate cost resource {id}"));
        }
    }
    Ok(rows)
}

/// Compares extracted and upstream unique flavour text entries by `(id, name)` pair, including
/// per-name ordering (`name_rank`) that item-card lookup depends on.
///
/// # Errors
///
/// Returns an error if duplicate `(id, name)` entries appear, the ledger is invalid, or Git fails.
pub(in crate::extract) fn check_flavour_text_parity(
    game: Game,
    extracted: &[FlavourTextDef],
    upstream: &[FlavourTextDef],
    ledger_root: &Path,
    repository: Option<&Path>,
) -> Result<DataParityReport, String> {
    let ext_rows = index_flavour_text(game, extracted)?;
    let up_rows = index_flavour_text(game, upstream)?;
    let diffs = compare_json_rows(&ext_rows, &up_rows);
    check_table_parity(
        game,
        ExtractedTable::FlavourText,
        [extracted.len(), upstream.len()],
        diffs,
        ledger_root,
        repository,
    )
}

fn index_flavour_text(
    game: Game,
    entries: &[FlavourTextDef],
) -> Result<BTreeMap<String, Value>, String> {
    let mut rows = BTreeMap::new();
    let mut name_counts: HashMap<&str, usize> = HashMap::new();
    for entry in entries {
        let count = name_counts.entry(entry.name.as_str()).or_insert(0);
        let rank = *count;
        *count += 1;
        let id = format!("{game}/flavour_text/{}/{}", entry.id, entry.name);
        let value = json!({
            "name_rank": rank,
            "origin": entry.origin,
            "text": entry.text,
        });
        if rows.insert(id.clone(), value).is_some() {
            return Err(format!("duplicate flavour text entry {id}"));
        }
    }
    Ok(rows)
}
