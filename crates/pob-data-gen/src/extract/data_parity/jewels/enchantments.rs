//! Data parity for `PoE` 1 item enchantments (`EnchantmentCatalog`).

use std::collections::BTreeMap;
use std::path::Path;

use pob_core::Game;

use crate::extract::data_parity::compare::{
    FieldDiffs,
    keyed::{compare_keyed_rows, push_diff_eq},
};
use crate::extract::data_parity::{DataParityReport, check_table_parity};
use crate::extract::pins::ExtractedTable;
use crate::game_data::EnchantmentCatalog;

/// Compares extracted and upstream `PoE` 1 enchantments against the ledger.
///
/// # Errors
///
/// Returns an error if reading the ledger or Git inspection fails.
pub(in crate::extract) fn check_enchantments_parity(
    extracted: &EnchantmentCatalog,
    upstream: &EnchantmentCatalog,
    ledger_root: &Path,
    repository: Option<&Path>,
) -> Result<DataParityReport, String> {
    let ext_rows = catalog_rows(extracted);
    let up_rows = catalog_rows(upstream);
    let diffs = compare_keyed_rows(&ext_rows, &up_rows, |ext, up| {
        let mut fields = FieldDiffs::new();
        push_diff_eq(&mut fields, "lines", ext, up);
        fields
    });
    check_table_parity(
        Game::Poe1,
        ExtractedTable::Enchantments,
        [ext_rows.len(), up_rows.len()],
        diffs,
        ledger_root,
        repository,
    )
}

fn catalog_rows(catalog: &EnchantmentCatalog) -> BTreeMap<String, Vec<String>> {
    let mut rows = BTreeMap::new();
    let sources = catalog
        .sources
        .iter()
        .map(|s| format!("{}={}", s.id, s.label))
        .collect();
    rows.insert("poe1/enchantments/sources".to_owned(), sources);
    for (skill, by_source) in &catalog.helmet {
        for (source, lines) in by_source {
            rows.insert(
                format!("poe1/enchantments/helmet/{skill}/{source}"),
                lines.clone(),
            );
        }
    }
    for (item_type, by_source) in &catalog.by_type {
        for (source, lines) in by_source {
            rows.insert(
                format!("poe1/enchantments/by_type/{item_type}/{source}"),
                lines.clone(),
            );
        }
    }
    rows
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::extract::data_parity::compare::ItemDiff;
    use crate::game_data::EnchantmentSourceDef;

    #[test]
    fn detects_enchantment_line_diff() {
        let make = |line: &str| EnchantmentCatalog {
            sources: vec![EnchantmentSourceDef {
                id: "ENDGAME".to_owned(),
                label: "Eternal Labyrinth".to_owned(),
            }],
            helmet: BTreeMap::from([(
                "Arc".to_owned(),
                BTreeMap::from([("ENDGAME".to_owned(), vec![line.to_owned()])]),
            )]),
            by_type: BTreeMap::new(),
        };
        let ext = catalog_rows(&make("Arc Chains an additional time"));
        let up = catalog_rows(&make("Arc Chains 2 additional times"));
        let diffs: BTreeMap<String, ItemDiff> = compare_keyed_rows(&ext, &up, |a, b| {
            let mut fields = FieldDiffs::new();
            push_diff_eq(&mut fields, "lines", a, b);
            fields
        });
        assert!(diffs.contains_key("poe1/enchantments/helmet/Arc/ENDGAME"));
    }
}
