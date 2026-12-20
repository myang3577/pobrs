//! Data parity for `PoE` 1 tattoos and runegrafts (`Vec<TattooDef>`).

use std::collections::BTreeMap;
use std::path::Path;

use pob_core::Game;

use crate::extract::pins::ExtractedTable;
use crate::game_data::TattooDef;

use crate::extract::data_parity::{
    DataParityReport, check_table_parity,
    compare::{
        FieldDiffs,
        keyed::{compare_keyed_rows, push_diff_eq},
    },
};

/// Compares extracted and upstream `PoE` 1 tattoos against the ledger.
///
/// # Errors
///
/// Returns an error if reading the ledger or Git inspection fails.
pub(in crate::extract) fn check_tattoos_parity(
    extracted: &[TattooDef],
    upstream: &[TattooDef],
    ledger_root: &Path,
    repository: Option<&Path>,
) -> Result<DataParityReport, String> {
    let ext_map: BTreeMap<String, &TattooDef> = extracted
        .iter()
        .map(|t| (format!("poe1/tattoos/{}", t.name), t))
        .collect();
    let up_map: BTreeMap<String, &TattooDef> = upstream
        .iter()
        .map(|t| (format!("poe1/tattoos/{}", t.name), t))
        .collect();
    let diffs = compare_keyed_rows(&ext_map, &up_map, |ext, up| {
        let mut fields = FieldDiffs::new();
        push_diff_eq(&mut fields, "icon", &ext.icon, &up.icon);
        push_diff_eq(
            &mut fields,
            "active_effect_image",
            &ext.active_effect_image,
            &up.active_effect_image,
        );
        push_diff_eq(&mut fields, "stats", &ext.stats, &up.stats);
        push_diff_eq(
            &mut fields,
            "target_type",
            &ext.target_type,
            &up.target_type,
        );
        push_diff_eq(
            &mut fields,
            "target_value",
            &ext.target_value,
            &up.target_value,
        );
        push_diff_eq(
            &mut fields,
            "min_connected",
            &ext.min_connected,
            &up.min_connected,
        );
        push_diff_eq(&mut fields, "legacy", &ext.legacy, &up.legacy);
        push_diff_eq(
            &mut fields,
            "override_type",
            &ext.override_type,
            &up.override_type,
        );
        fields
    });
    check_table_parity(
        Game::Poe1,
        ExtractedTable::Tattoos,
        [extracted.len(), upstream.len()],
        diffs,
        ledger_root,
        repository,
    )
}
