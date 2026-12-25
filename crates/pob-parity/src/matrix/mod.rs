//! The effect matrix: cases that change one thing in a base build, and the ledger of the cases that
//! fail.

mod base;
mod case;
mod cause;
mod evaluate;
mod report;
mod topic;
mod variations;

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::path::Path;

use pob_build::GameData;
use pob_core::Game;
use serde::{Deserialize, Serialize};

use crate::diff::BuildParityReport;
use crate::ledger::{self, Entries, EntryKind};
use crate::verify::format_diff;
pub(crate) use case::Matrix;
use cause::Causes;
pub(crate) use cause::{is_parsed, item_line};
use evaluate::Outcome;

pub use crate::ledger::{LedgerReport, OutputKeyReport};
pub(crate) use report::render_section;

/// Outcome counts of one case kind.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct KindScore {
    /// Case kind, for example `mods`.
    pub kind: String,
    /// Cases in which every value matches.
    pub passed: usize,
    /// Cases with a value that differs.
    pub failed: usize,
    /// Cases that change only nested values that the engine does not emit.
    pub uncompared: usize,
    /// Changes that change no upstream output. They are not cases.
    pub no_effect: usize,
}

/// Verification result of the matrix of one game.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MatrixReport {
    /// Game.
    pub game: Game,
    /// Outcome counts by kind.
    pub kinds: Vec<KindScore>,
    /// Base builds that do not match upstream, with the keys.
    pub base_failures: Vec<String>,
    /// Ledger IDs of the nested tables with a value that the engine does not emit.
    pub missing_tables: Vec<String>,
    /// Number of base builds and cases that differ on each output key that a client data entry
    /// excuses in every comparison.
    pub client_data: BTreeMap<String, usize>,
    /// Difference to the ledger.
    pub ledger: LedgerReport,
}

impl MatrixReport {
    /// Returns `true` when the bases match and the ledger has exactly the failing cases.
    #[must_use]
    pub const fn is_clean(&self) -> bool {
        self.base_failures.is_empty() && self.ledger.is_clean()
    }
}

impl KindScore {
    /// Returns the number of cases.
    #[must_use]
    pub const fn cases(&self) -> usize {
        self.passed + self.failed + self.uncompared
    }

    /// Returns `true` for a kind of the variations.
    #[must_use]
    pub fn is_variation(&self) -> bool {
        self.kind.starts_with(case::VARIATIONS)
    }
}

/// Evaluates the matrix of a game and compares the failing cases with the ledger.
///
/// # Errors
///
/// Returns a message if a matrix file or a ledger file is missing or invalid.
pub fn verify_matrix(
    corpus: &Path,
    ledger_dir: &Path,
    game_data: &GameData,
) -> Result<MatrixReport, String> {
    verify_loaded(
        &Matrix::load(corpus, game_data.game)?,
        ledger_dir,
        game_data,
    )
}

/// Evaluates a loaded matrix and compares the failing cases with the ledger.
pub(crate) fn verify_loaded(
    matrix: &Matrix,
    ledger_dir: &Path,
    game_data: &GameData,
) -> Result<MatrixReport, String> {
    let entries = ledger::load(ledger_dir, game_data.game)?;
    Ok(verify_loaded_with_entries(matrix, &entries, game_data))
}

/// Evaluates a loaded matrix against the ledger entries of its game.
pub(crate) fn verify_loaded_with_entries(
    matrix: &Matrix,
    entries: &Entries,
    game_data: &GameData,
) -> MatrixReport {
    let run = evaluate::run(
        matrix,
        game_data,
        &ledger::client_output_keys(entries, game_data.game),
    );
    let entries = ledger::filter_kind(entries, EntryKind::Matrix);
    MatrixReport {
        game: game_data.game,
        kinds: report::kind_scores(matrix, &run),
        ledger: ledger::compare(&run.failures(matrix), &entries),
        base_failures: run.base_failures,
        missing_tables: run.missing_tables,
        client_data: run.client_data,
    }
}

/// Maps failing matrix, variation, and output table IDs, and the IDs of the `client_keys` that
/// differ, to their ledger file paths (without `.txt`).
///
/// # Errors
///
/// Returns a message if a base build does not match.
pub(crate) fn failing_ledger_files(
    matrix: &Matrix,
    game_data: &GameData,
    client_keys: &BTreeSet<String>,
) -> Result<BTreeMap<String, String>, String> {
    let run = evaluate::run(matrix, game_data, client_keys);
    if let Some(failure) = run.base_failures.first() {
        return Err(format!("base build does not match: {failure}"));
    }
    let case_files: BTreeMap<&str, String> = matrix
        .cases
        .iter()
        .map(|case| (case.id.as_str(), topic::ledger_file(case)))
        .collect();
    Ok(run
        .failures(matrix)
        .into_keys()
        .map(|id| {
            let file = case_files
                .get(id.as_str())
                .cloned()
                .unwrap_or_else(|| ledger::output_ledger_file(matrix.game));
            (id, file)
        })
        .chain(ledger::output_ledger_files(matrix.game, &run.client_data))
        .collect())
}

/// Writes the matrix ledger of a game again, preserving non-matrix ledger entries. Returns the
/// number of entries that the matrix needs.
///
/// # Errors
///
/// Returns a message if a base build does not match, if a matrix file is missing or invalid, or if
/// the ledger cannot be written.
pub fn write_ledger(
    corpus: &Path,
    ledger_dir: &Path,
    game_data: &GameData,
) -> Result<usize, String> {
    let matrix = Matrix::load(corpus, game_data.game)?;
    let entries = ledger::load(ledger_dir, game_data.game)?;
    let client_keys = ledger::client_output_keys(&entries, game_data.game);
    let mut files = failing_ledger_files(&matrix, game_data, &client_keys)?;
    let matrix_count = files.len();
    for id in entries.into_keys() {
        let file = match ledger::entry_kind(&id) {
            EntryKind::RealBuild | EntryKind::SyntheticBuild => {
                format!("{}/builds", game_data.game)
            }
            EntryKind::RealSaved | EntryKind::SyntheticSaved => {
                format!("{}/saved", game_data.game)
            }
            EntryKind::BuildExport => format!("{}/build-export", game_data.game),
            EntryKind::OutputKey => ledger::output_ledger_file(game_data.game),
            EntryKind::Matrix => continue,
        };
        files.insert(id, file);
    }
    ledger::write_game(ledger_dir, game_data.game, &files)?;
    Ok(matrix_count)
}

/// Lists the failing cases of a game by cause. It does not read the ledger, so it also lists the
/// differences that the ledger excuses.
///
/// # Errors
///
/// Returns a message if a matrix file is missing or invalid.
pub fn list_gaps(corpus: &Path, game_data: &GameData) -> Result<String, String> {
    let matrix = Matrix::load(corpus, game_data.game)?;
    let run = evaluate::run(&matrix, game_data, &BTreeSet::new());
    let causes = cause::group(&Causes::new(&matrix, game_data), &matrix, &run.outcomes);
    Ok(report::render_gaps(&matrix, causes))
}

/// Lists ledger entries of a game by cause, without the differences on `client_keys`.
pub(crate) fn list_entries(
    matrix: &Matrix,
    ids: &BTreeSet<String>,
    game_data: &GameData,
    client_keys: &BTreeSet<String>,
) -> String {
    let causes = Causes::new(matrix, game_data);
    let mut listed = matrix.clone();
    listed.cases.retain(|case| ids.contains(&case.id));
    let run = evaluate::run(&listed, game_data, client_keys);
    let groups = cause::group(&causes, &listed, &run.outcomes);
    let mut text = format!("\n# {}\n{}", matrix.game, report::render_groups(groups));
    let is_case = |id: &String| listed.cases.iter().any(|case| case.id == *id);
    for id in ids.iter().filter(|id| !is_case(id)) {
        let _ = writeln!(text, "\nNot a case: {id}");
    }
    text
}

/// Returns `true` for the ID of a matrix case or a variation.
pub(crate) fn is_case_id(id: &str) -> bool {
    let parts: Vec<_> = id.split('/').collect();
    match parts.get(1) {
        Some(&case::VARIATIONS) => parts.len() > 3,
        Some(kind) => case::KINDS.contains(kind) && parts.len() > 2,
        None => false,
    }
}

/// Describes one case and lists the keys that differ from upstream.
///
/// # Errors
///
/// Returns a message if the matrix cannot be loaded or does not have the case.
pub(crate) fn diff_case(corpus: &Path, id: &str, game_data: &GameData) -> Result<String, String> {
    let mut matrix = Matrix::load(corpus, game_data.game)?;
    let total_keys = matrix.cases.len();
    matrix.cases.retain(|case| case.id == id);
    let Some(case) = matrix.cases.first().cloned() else {
        return Err(format!("no case {id} in {total_keys} cases"));
    };
    let run = evaluate::run(&matrix, game_data, &BTreeSet::new());
    let mut text = format!("base: {}\n", case.base);
    for (region, value) in case.regions() {
        let _ = writeln!(text, "{region}: {}", value.trim());
    }
    if let case::Change::Edits(edits) = &case.change {
        for (index, edit) in edits.iter().enumerate() {
            let _ = writeln!(
                text,
                "edit {}:\n{}\nby:\n{}",
                index + 1,
                edit.find,
                edit.replace
            );
        }
    }
    let _ = writeln!(text, "{} keys change upstream\n", case.output.len());
    let result = match &run.outcomes[0] {
        Outcome::Pass => "every key matches".to_owned(),
        Outcome::Uncompared => format!("not compared: {}", run.missing_tables.join(", ")),
        Outcome::Error(message) => message.clone(),
        Outcome::Differ(mismatches) => format_diff(&BuildParityReport {
            build_id: id.to_owned(),
            total_keys: case.output.len(),
            matched_keys: 0,
            covered_keys: 0,
            mismatches: mismatches.clone(),
        }),
    };
    Ok(text + &result)
}
