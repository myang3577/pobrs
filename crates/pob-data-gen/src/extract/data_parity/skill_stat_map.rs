//! Compares the hand-written global skill stat map with upstream at the same pin.

use std::fs;
use std::path::Path;

use pob_core::Game;

use super::compare::{Rows, compare_json_rows};
use super::{DataParityReport, check_table_parity};
use crate::extract::pins::ExtractedTable;

pub(in crate::extract) fn read_upstream_stat_map(path: &Path) -> Result<Rows, String> {
    let bytes =
        fs::read(path).map_err(|err| format!("failed to read {}: {err}", path.display()))?;
    serde_json::from_slice(&bytes).map_err(|err| format!("invalid {}: {err}", path.display()))
}

pub(in crate::extract) fn check_stat_map_parity(
    game: Game,
    local: Rows,
    upstream: Rows,
    ledger: &Path,
    repository: Option<&Path>,
) -> Result<DataParityReport, String> {
    let table = ExtractedTable::SkillStatMap;
    let index = |rows: Rows| -> Rows {
        rows.into_iter()
            .map(|(id, row)| (format!("{game}/{}/{id}", table.as_str()), row))
            .collect()
    };
    let counts = [local.len(), upstream.len()];
    let diffs = compare_json_rows(&index(local), &index(upstream));
    check_table_parity(game, table, counts, diffs, ledger, repository)
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn reports_a_changed_entry_by_stat_id_and_field() -> Result<(), String> {
        let local = Rows::from([("crit_chance".to_owned(), json!({ "div": null }))]);
        let upstream = Rows::from([("crit_chance".to_owned(), json!({ "div": 100 }))]);
        let report = check_stat_map_parity(
            Game::Poe2,
            local,
            upstream,
            Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("ledger")
                .as_path(),
            None,
        )?;
        let id = "poe2/skill_stat_map/crit_chance";
        assert_eq!(report.ledger.new_failures, [id]);
        assert_eq!(report.diffs[id].fields["div"], [json!(null), json!(100)]);
        Ok(())
    }
}
