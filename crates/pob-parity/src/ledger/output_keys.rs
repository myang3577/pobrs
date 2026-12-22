//! Ledger entries `<game>/output/<name>`. A nested output table names the values that the engine
//! does not emit. Each other name is an output key that a client data entry excuses in every
//! comparison of the game.

use std::collections::{BTreeMap, BTreeSet};

use pob_core::Game;
use serde::{Deserialize, Serialize};

use super::{Entries, EntryKind, Failures, LedgerReport, compare, filter_kind};

/// Nested tables of `mainOutput` that the matrix captures.
pub(crate) const NESTED_TABLES: [&str; 3] = ["MainHand", "Minion", "OffHand"];

/// Number of comparisons that differ on each output key.
pub(crate) type KeyCounts = BTreeMap<String, usize>;

/// Ledger ID of an output key, or of a nested output table.
#[must_use]
pub(crate) fn output_entry_id(game: Game, name: &str) -> String {
    format!("{game}/output/{name}")
}

/// Ledger file of the output entries of a game, without `.txt`.
#[must_use]
pub(crate) fn output_ledger_file(game: Game) -> String {
    format!("{game}/output")
}

/// Maps the ledger IDs of the output keys that differ to their ledger file.
pub(crate) fn output_ledger_files(
    game: Game,
    counts: &KeyCounts,
) -> impl Iterator<Item = (String, String)> {
    counts
        .keys()
        .map(move |key| (output_entry_id(game, key), output_ledger_file(game)))
}

/// Returns the output keys that `entries` excuse in every comparison of a game. An entry
/// without a client data reason excuses no key.
#[must_use]
pub(crate) fn client_output_keys(entries: &Entries, game: Game) -> BTreeSet<String> {
    let prefix = output_entry_id(game, "");
    entries
        .iter()
        .filter(|(id, _)| id.starts_with(&prefix))
        .filter_map(|(_, entry)| entry.keys.clone())
        .flatten()
        .collect()
}

/// The output keys that follow the game client in every comparison of a game.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct OutputKeyReport {
    /// Number of corpus builds, base builds, matrix cases, and variations that differ on the key of
    /// each entry, by ledger ID.
    pub comparisons: BTreeMap<String, usize>,
    /// Difference to the ledger. An entry is stale when no comparison differs on its key.
    pub ledger: LedgerReport,
}

impl OutputKeyReport {
    /// Adds the counts of the comparisons, and compares them with the ledger entries of all games.
    pub(crate) fn new<'a>(
        counts: impl IntoIterator<Item = (Game, &'a KeyCounts)>,
        entries: &Entries,
    ) -> Self {
        let mut comparisons = BTreeMap::new();
        let mut differing = Failures::new();
        for (game, keys) in counts {
            for (key, count) in keys {
                let id = output_entry_id(game, key);
                *comparisons.entry(id.clone()).or_insert(0) += count;
                differing.insert(id, BTreeSet::from([key.clone()]));
            }
        }
        Self {
            comparisons,
            ledger: compare(&differing, &filter_kind(entries, EntryKind::OutputKey)),
        }
    }

    /// Lines of the entries that excuse a difference, with the number of comparisons.
    #[must_use]
    pub fn lines(&self, id_text: impl Fn(&str) -> String) -> Vec<String> {
        self.comparisons
            .iter()
            .map(|(id, count)| format!("{}: {count} comparisons differ", id_text(id)))
            .collect()
    }
}
