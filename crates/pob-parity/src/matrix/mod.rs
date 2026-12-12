//! The effect matrix: cases that change one thing in a base build, and the ledger of the cases that
//! fail.

mod base;
mod case;
mod cause;
mod evaluate;
mod ledger;
mod report;
mod topic;
mod variations;

use std::collections::BTreeSet;
use std::fmt::Write as _;
use std::path::Path;

use pob_app::GameBundle;
use pob_core::Game;
use serde::{Deserialize, Serialize};

use crate::diff::BuildParityReport;
use crate::verify::format_diff;
pub(crate) use case::Matrix;
use cause::Causes;
use evaluate::{MatrixRun, Outcome};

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

/// Difference between the failing cases and the ledger.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct LedgerReport {
    /// Failing cases that the ledger does not have.
    pub new_failures: Vec<String>,
    /// Ledger entries that pass, or that are not a case.
    pub stale: Vec<String>,
    /// Number of entries with a reason.
    pub with_reason: usize,
    /// Number of entries without a reason.
    pub without_reason: usize,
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
    /// Difference to the ledger.
    pub ledger: LedgerReport,
}

impl MatrixReport {
    /// Returns `true` when the bases match and the ledger has exactly the failing cases.
    #[must_use]
    pub const fn is_clean(&self) -> bool {
        self.base_failures.is_empty()
            && self.ledger.new_failures.is_empty()
            && self.ledger.stale.is_empty()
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

fn load_and_run(corpus: &Path, bundle: &GameBundle) -> Result<(Matrix, MatrixRun), String> {
    let matrix = Matrix::load(corpus, bundle.game)?;
    let run = evaluate::run(&matrix, bundle);
    Ok((matrix, run))
}

/// Evaluates the matrix of a game and compares the failing cases with the ledger.
///
/// # Errors
///
/// Returns a message if a matrix file or a ledger file is missing or invalid.
pub fn verify_matrix(
    corpus: &Path,
    ledger_dir: &Path,
    bundle: &GameBundle,
) -> Result<MatrixReport, String> {
    verify_loaded(&Matrix::load(corpus, bundle.game)?, ledger_dir, bundle)
}

/// Evaluates a loaded matrix and compares the failing cases with the ledger.
pub(crate) fn verify_loaded(
    matrix: &Matrix,
    ledger_dir: &Path,
    bundle: &GameBundle,
) -> Result<MatrixReport, String> {
    let entries = ledger::load(ledger_dir, bundle.game)?;
    let run = evaluate::run(matrix, bundle);
    Ok(MatrixReport {
        game: bundle.game,
        kinds: report::kind_scores(matrix, &run),
        ledger: ledger::compare(&run.failing_ids(matrix), &entries),
        base_failures: run.base_failures,
        missing_tables: run.missing_tables,
    })
}

/// Returns the IDs in the ledger of a game.
///
/// # Errors
///
/// Returns a message if a ledger file is missing or invalid.
pub(crate) fn ledger_ids(ledger_dir: &Path, game: Game) -> Result<BTreeSet<String>, String> {
    Ok(ledger::load(ledger_dir, game)?.into_keys().collect())
}

/// Writes the ledger of a game again. Returns the number of entries.
///
/// # Errors
///
/// Returns a message if a base build does not match, if a matrix file is missing or invalid, or if
/// the ledger cannot be written.
pub fn write_ledger(
    corpus: &Path,
    ledger_dir: &Path,
    bundle: &GameBundle,
) -> Result<usize, String> {
    let (matrix, run) = load_and_run(corpus, bundle)?;
    if let Some(failure) = run.base_failures.first() {
        return Err(format!("base build does not match: {failure}"));
    }
    let failing = run.failing_ids(&matrix);
    ledger::write(ledger_dir, &matrix, &failing)?;
    Ok(failing.len())
}

/// Lists the failing cases of a game by cause.
///
/// # Errors
///
/// Returns a message if a matrix file is missing or invalid.
pub fn list_gaps(corpus: &Path, bundle: &GameBundle) -> Result<String, String> {
    let (matrix, run) = load_and_run(corpus, bundle)?;
    let causes = cause::group(&Causes::new(&matrix, bundle), &matrix, &run.outcomes);
    Ok(report::render_gaps(&matrix, causes))
}

/// Lists ledger entries of a game by cause.
pub(crate) fn list_entries(matrix: &Matrix, ids: &BTreeSet<String>, bundle: &GameBundle) -> String {
    let causes = Causes::new(matrix, bundle);
    let mut listed = matrix.clone();
    listed.cases.retain(|case| ids.contains(&case.id));
    let run = evaluate::run(&listed, bundle);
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
pub(crate) fn diff_case(corpus: &Path, id: &str, bundle: &GameBundle) -> Result<String, String> {
    let mut matrix = Matrix::load(corpus, bundle.game)?;
    let total_keys = matrix.cases.len();
    matrix.cases.retain(|case| case.id == id);
    let Some(case) = matrix.cases.first().cloned() else {
        return Err(format!("no case {id} in {total_keys} cases"));
    };
    if let Ok(path) = std::env::var("DBG_DUMP_XML") {
        let _ = std::fs::write(path, matrix.render(&case)?);
    }
    let run = evaluate::run(&matrix, bundle);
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
