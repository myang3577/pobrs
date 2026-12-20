//! Data parity for Legion (timeless jewel) substitute and addition passives (`PoE` 1 and `PoE` 2).

use std::collections::BTreeMap;
use std::path::Path;

use pob_core::Game;
use serde_json::json;

use crate::extract::pins::ExtractedTable;
use crate::game_data::{LegionNodeDef, LegionStat};

use crate::extract::data_parity::compare::FieldDiffs;
use crate::extract::data_parity::compare::keyed::{compare_keyed_rows, push_diff_eq};
use crate::extract::data_parity::{DataParityReport, check_table_parity};

/// Compares extracted and upstream Legion passives (`nodes` and `additions`) by row position
/// against the ledger.
///
/// # Errors
///
/// Returns an error if reading the ledger or Git inspection fails.
pub(in crate::extract) fn check_legion_parity(
    game: Game,
    extracted: (&[LegionNodeDef], &[LegionNodeDef]),
    upstream: (&[LegionNodeDef], &[LegionNodeDef]),
    ledger_root: &Path,
    repository: Option<&Path>,
) -> Result<DataParityReport, String> {
    let ext_rows = index_legion(game, extracted.0, extracted.1);
    let up_rows = index_legion(game, upstream.0, upstream.1);
    let diffs = compare_keyed_rows(&ext_rows, &up_rows, |ext, up| diff_legion_node(ext, up));
    check_table_parity(
        game,
        ExtractedTable::Legion,
        [ext_rows.len(), up_rows.len()],
        diffs,
        ledger_root,
        repository,
    )
}

fn index_legion<'a>(
    game: Game,
    nodes: &'a [LegionNodeDef],
    additions: &'a [LegionNodeDef],
) -> BTreeMap<String, &'a LegionNodeDef> {
    let mut rows = BTreeMap::new();
    for (idx, node) in nodes.iter().enumerate() {
        rows.insert(format!("{game}/legion/node/{idx:04}"), node);
    }
    for (idx, addition) in additions.iter().enumerate() {
        rows.insert(format!("{game}/legion/addition/{idx:04}"), addition);
    }
    rows
}

fn diff_legion_node(ext: &LegionNodeDef, up: &LegionNodeDef) -> FieldDiffs {
    let mut diffs = FieldDiffs::new();
    push_diff_eq(&mut diffs, "id", &ext.id, &up.id);
    push_diff_eq(&mut diffs, "name", &ext.name, &up.name);
    push_diff_eq(&mut diffs, "stat_lines", &ext.stat_lines, &up.stat_lines);
    push_diff_eq(
        &mut diffs,
        "sorted_stats",
        &ext.sorted_stats,
        &up.sorted_stats,
    );
    if !stats_equal(&ext.stats, &up.stats) {
        diffs.insert("stats".to_owned(), [json!(ext.stats), json!(up.stats)]);
    }
    diffs
}

fn stats_equal(ext: &[LegionStat], up: &[LegionStat]) -> bool {
    ext.len() == up.len()
        && ext.iter().zip(up).all(|(a, b)| {
            a.key == b.key
                && a.index == b.index
                && a.fmt == b.fmt
                && (a.min - b.min).abs() <= 1e-9
                && (a.max - b.max).abs() <= 1e-9
        })
}
