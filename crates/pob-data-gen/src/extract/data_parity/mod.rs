//! Data parity: compares a table extracted directly from local game files against the same table
//! exported from upstream `PathOfBuilding` at the same game patch, field by field, with a
//! shrink-only ledger for upstream hand edits.

mod compare;
#[cfg(feature = "game-files")]
pub(super) mod data_files;
#[cfg(feature = "game-files")]
pub(super) mod jewels;
mod ledger;
#[cfg(feature = "game-files")]
pub(super) mod mods;
#[cfg(feature = "game-files")]
pub(super) mod monsters;
#[cfg(feature = "game-files")]
pub(super) mod skill_stat_map;
#[cfg(feature = "game-files")]
pub(super) mod skills;
#[cfg(feature = "game-files")]
pub(super) mod small;
#[cfg(feature = "game-files")]
pub(super) mod sources;
#[cfg(feature = "game-files")]
pub(super) mod stat_descriptions;
#[cfg(feature = "game-files")]
pub(super) mod trade;
#[cfg(feature = "game-files")]
pub(super) mod tree;

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::path::Path;

use pob_core::Game;
use serde::Serialize;

#[cfg(feature = "game-files")]
pub use compare::json_files::compare_json;
#[cfg(test)]
pub(in crate::extract) use compare::test_ring_base;
pub use compare::{FieldDiffs, ItemDiff, compare_bases};
pub use ledger::LedgerReport;

use super::pins::ExtractedTable;
use ledger::{Additions, check_shrink_only, compare_ledger, load_ledger};

use crate::game_data::BaseItemDef;

/// Full report of a data parity run for one game and table.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct DataParityReport {
    /// Target game.
    pub game: Game,
    /// Table name (for example `bases`).
    pub table: String,
    /// Number of items extracted from the game files.
    pub extracted_count: usize,
    /// Number of items in the upstream reference table.
    pub upstream_count: usize,
    /// Every item that differs between extracted and upstream, keyed by ledger entry ID.
    pub diffs: BTreeMap<String, ItemDiff>,
    /// Ledger comparison (new failures, stale entries, ledgered entries).
    pub ledger: LedgerReport,
    /// Entries added to an existing ledger without a pin change or a client data reason.
    pub disallowed_additions: Vec<String>,
    /// Entries that the branch adds with a reason that starts with
    /// [`CLIENT_DATA_REASON`](super::pins::CLIENT_DATA_REASON), for a separate review.
    pub client_data_additions: Vec<String>,
}

impl DataParityReport {
    /// Returns `true` when every diff is ledgered with a reason, no ledger entry is stale, and
    /// no disallowed ledger additions were made.
    #[must_use]
    pub const fn is_clean(&self) -> bool {
        self.ledger.is_clean() && self.disallowed_additions.is_empty()
    }

    /// Formats a human-readable error description when [`Self::is_clean`] is `false`.
    #[must_use]
    pub fn failure_message(&self) -> String {
        let mut msg = format!(
            "data parity failed for {} {} (extracted={}, upstream={}, diffs={}, ledgered={})\n",
            self.game,
            self.table,
            self.extracted_count,
            self.upstream_count,
            self.diffs.len(),
            self.ledger.ledgered.len()
        );
        append_unledgered(&mut msg, &self.ledger.new_failures, &self.diffs);
        append_id_list(&mut msg, "stale ledger entries", &self.ledger.stale);
        append_id_list(
            &mut msg,
            "disallowed ledger additions without pin change or client data reason",
            &self.disallowed_additions,
        );
        msg
    }
}

fn append_unledgered(msg: &mut String, ids: &[String], diffs: &BTreeMap<String, ItemDiff>) {
    if ids.is_empty() {
        return;
    }
    let _ = writeln!(msg, "unledgered differences ({}):", ids.len());
    for id in ids {
        if let Some(diff) = diffs.get(id) {
            let _ = writeln!(msg, "  - {id} [{}]", diff.kind);
            for (field, [extracted, upstream]) in &diff.fields {
                let _ = writeln!(
                    msg,
                    "      {field}: extracted={extracted} upstream={upstream}"
                );
            }
        }
    }
}

fn append_id_list(msg: &mut String, heading: &str, ids: &[String]) {
    if ids.is_empty() {
        return;
    }
    let _ = writeln!(msg, "{heading} ({}):", ids.len());
    for id in ids {
        let _ = writeln!(msg, "  - {id}");
    }
}

/// Compares `extracted` and `upstream` base items against the ledger at `ledger_root`, enforcing
/// shrink-only rules against `repository` when `repository` is provided.
///
/// # Errors
///
/// Returns an error if the ledger file is invalid or Git inspection fails.
pub fn check_bases_parity(
    game: Game,
    extracted: &[BaseItemDef],
    upstream: &[BaseItemDef],
    ledger_root: &Path,
    repository: Option<&Path>,
) -> Result<DataParityReport, String> {
    check_table_parity(
        game,
        ExtractedTable::Bases,
        [extracted.len(), upstream.len()],
        compare_bases(game, extracted, upstream)?,
        ledger_root,
        repository,
    )
}

fn check_table_parity(
    game: Game,
    table: ExtractedTable,
    [extracted_count, upstream_count]: [usize; 2],
    diffs: BTreeMap<String, ItemDiff>,
    ledger_root: &Path,
    repository: Option<&Path>,
) -> Result<DataParityReport, String> {
    let entries = load_ledger(ledger_root, game, table)?;
    let ledger = compare_ledger(&diffs, &entries);
    let additions = match repository {
        Some(repo) => check_shrink_only(repo, ledger_root, game, table, &entries)?,
        None => Additions::default(),
    };
    Ok(DataParityReport {
        game,
        table: table.as_str().to_owned(),
        extracted_count,
        upstream_count,
        diffs,
        ledger,
        disallowed_additions: additions.disallowed,
        client_data_additions: additions.client_data,
    })
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::compare::test_ring_base;
    use super::*;

    #[test]
    fn flags_unledgered_and_stale_entries() -> Result<(), String> {
        let root =
            std::env::temp_dir().join(format!("pob-data-gen-data-parity-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        let ledger_dir = root.join("ledger");
        fs::create_dir_all(ledger_dir.join("poe2")).map_err(|err| err.to_string())?;
        fs::write(
            ledger_dir.join("poe2/bases.txt"),
            "# known hand edit\npoe2/bases/Metadata/Items/Rings/Ring1\t{\"req_level\":[12,10]}\n\
             # stale entry\npoe2/bases/Metadata/Items/Rings/Ring2\t{\"req_level\":[7,5]}\n",
        )
        .map_err(|err| err.to_string())?;

        let upstream = vec![
            test_ring_base("Metadata/Items/Rings/Ring1", "Iron Ring", 10, None)?,
            test_ring_base("Metadata/Items/Rings/Ring2", "Coral Ring", 5, None)?,
            test_ring_base("Metadata/Items/Rings/Ring3", "Ruby Ring", 12, None)?,
        ];
        let extracted = vec![
            test_ring_base("Metadata/Items/Rings/Ring1", "Iron Ring", 12, None)?,
            test_ring_base("Metadata/Items/Rings/Ring2", "Coral Ring", 5, None)?,
            test_ring_base("Metadata/Items/Rings/Ring3", "Ruby Ring", 14, None)?,
        ];

        let report = check_bases_parity(Game::Poe2, &extracted, &upstream, &ledger_dir, None)?;
        assert!(!report.is_clean());
        assert_eq!(
            report.ledger.ledgered,
            ["poe2/bases/Metadata/Items/Rings/Ring1"]
        );
        assert_eq!(
            report.ledger.stale,
            ["poe2/bases/Metadata/Items/Rings/Ring2"]
        );
        assert_eq!(
            report.ledger.new_failures,
            ["poe2/bases/Metadata/Items/Rings/Ring3"]
        );
        let _ = fs::remove_dir_all(&root);
        Ok(())
    }
}
