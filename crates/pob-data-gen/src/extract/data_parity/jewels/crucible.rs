//! Data parity for `PoE` 1 Crucible weapon passive modifiers (`Vec<CrucibleMod>`).

use std::collections::{BTreeMap, HashSet};
use std::path::Path;

use pob_core::Game;
use serde_json::json;

use crate::extract::data_parity::compare::keyed::{compare_keyed_rows, push_diff_eq};
use crate::extract::data_parity::compare::{FieldDiffs, ItemDiff};
use crate::extract::data_parity::{DataParityReport, check_table_parity};
use crate::extract::pins::ExtractedTable;
use crate::game_data::CrucibleMod;

/// Compares extracted and upstream `PoE` 1 Crucible modifiers against the ledger.
///
/// # Errors
///
/// Returns an error if reading the ledger or Git inspection fails.
pub(in crate::extract) fn check_crucible_parity(
    extracted: &[CrucibleMod],
    upstream: &[CrucibleMod],
    ledger_root: &Path,
    repository: Option<&Path>,
) -> Result<DataParityReport, String> {
    let ext_map: BTreeMap<String, &CrucibleMod> = extracted
        .iter()
        .map(|m| (format!("poe1/crucible/{}", m.id), m))
        .collect();
    let up_map: BTreeMap<String, &CrucibleMod> = upstream
        .iter()
        .map(|m| (format!("poe1/crucible/{}", m.id), m))
        .collect();
    let mut diffs = compare_keyed_rows(&ext_map, &up_map, |ext, up| {
        let mut fields = FieldDiffs::new();
        push_diff_eq(&mut fields, "tier", &ext.tier, &up.tier);
        push_diff_eq(&mut fields, "locations", &ext.locations, &up.locations);
        push_diff_eq(&mut fields, "lines", &ext.lines, &up.lines);
        push_diff_eq(&mut fields, "tags", &ext.tags, &up.tags);
        push_diff_eq(&mut fields, "weights", &ext.weights, &up.weights);
        fields
    });

    let up_ids: HashSet<&str> = upstream.iter().map(|m| m.id.as_str()).collect();
    let ext_ids: HashSet<&str> = extracted.iter().map(|m| m.id.as_str()).collect();
    let ext_common: Vec<&str> = extracted
        .iter()
        .map(|m| m.id.as_str())
        .filter(|id| up_ids.contains(id))
        .collect();
    let up_common: Vec<&str> = upstream
        .iter()
        .map(|m| m.id.as_str())
        .filter(|id| ext_ids.contains(id))
        .collect();
    if ext_common != up_common {
        diffs.insert(
            "poe1/crucible/__order__".to_owned(),
            ItemDiff {
                kind: "field_mismatch".to_owned(),
                fields: FieldDiffs::from([(
                    "dropdown_order".to_owned(),
                    [json!(ext_common), json!(up_common)],
                )]),
            },
        );
    }

    check_table_parity(
        Game::Poe1,
        ExtractedTable::Crucible,
        [extracted.len(), upstream.len()],
        diffs,
        ledger_root,
        repository,
    )
}
