//! The build planner files (`.build`) of the `PoE` 2 builds of the corpus and of their edited
//! copies, against the files of upstream.
//!
//! `build-export/poe2/edited/` has the edited copies of the corpus builds, as `<build>.<edit>.xml`.
//! `build-export/poe2/upstream/<case>/` has the files of upstream for the build `<case>` of
//! `poe2/builds/` or `build-export/poe2/edited/`, or `error.txt` when upstream fails on it.
//! `tools/parity/capture_build_export.sh` writes them.

mod files;

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

use pob_build::{GameData, import_build_input, settle_imported_build};
use serde::{Deserialize, Serialize};

use crate::ledger::{self, Entries, Failures, LedgerReport};
use crate::parallel::parallel;
use crate::verify::list_builds;

/// Directory of the build export cases in the corpus.
const DIR: &str = "build-export/poe2";

/// The comparison of the build planner files of all cases.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct BuildExportReport {
    /// Cases whose files were compared.
    pub cases: usize,
    /// Files that were compared.
    pub files: usize,
    /// Files that are the same as those of upstream.
    pub matched: usize,
    /// Cases that upstream fails on. They have no files to compare.
    pub upstream_failures: Vec<String>,
    /// Cases that `pobrs` failed to load or export.
    #[serde(default)]
    pub case_failures: Vec<String>,
    /// One line for each file that differs, or each case that `pobrs` fails on.
    pub mismatches: Vec<String>,
    /// Difference details keyed by ledger ID (`<game>/build-export/<case>/<file>`).
    #[serde(default)]
    pub mismatch_details: BTreeMap<String, String>,
    /// Difference to the ledger.
    #[serde(default)]
    pub ledger: LedgerReport,
}

impl BuildExportReport {
    /// Returns `true` when no case errored and the ledger has exactly the differing files.
    #[must_use]
    pub const fn is_clean(&self) -> bool {
        self.case_failures.is_empty() && self.ledger.is_clean()
    }
}

/// A build and the directory of the files of upstream.
struct Case {
    id: String,
    build: PathBuf,
    upstream: PathBuf,
}

/// Lists the cases. A build without files of upstream, or files of upstream without a build, is
/// an error: the corpus is not captured again after a change.
fn list_cases(corpus: &Path) -> Result<Vec<Case>, String> {
    let dir = corpus.join(DIR);
    let mut builds = list_builds(&corpus.join("poe2/builds"))?;
    builds.extend(list_builds(&dir.join("edited"))?);
    let upstream = dir.join("upstream");
    let read_error = |err: std::io::Error| format!("failed to read {}: {err}", upstream.display());
    let mut captured = BTreeSet::new();
    for entry in fs::read_dir(&upstream).map_err(read_error)? {
        captured.insert(
            entry
                .map_err(read_error)?
                .file_name()
                .to_string_lossy()
                .into_owned(),
        );
    }
    let cases: Vec<Case> = builds
        .into_iter()
        .map(|build| {
            let id = build
                .file_stem()
                .map_or_else(String::new, |stem| stem.to_string_lossy().into_owned());
            Case {
                upstream: upstream.join(&id),
                id,
                build,
            }
        })
        .collect();
    let ids: BTreeSet<&str> = cases.iter().map(|case| case.id.as_str()).collect();
    let missing: Vec<&str> = ids
        .iter()
        .filter(|id| !captured.contains(**id))
        .copied()
        .collect();
    let orphans: Vec<&str> = captured
        .iter()
        .map(String::as_str)
        .filter(|id| !ids.contains(id))
        .collect();
    if !missing.is_empty() || !orphans.is_empty() {
        return Err(format!(
            "the build planner files of upstream in {} do not match the builds. Builds without \
             files: {}. Files without a build: {}. Run `tools/parity/capture_build_export.sh`",
            upstream.display(),
            missing.join(", "),
            orphans.join(", ")
        ));
    }
    Ok(cases)
}

/// The outcome of one case.
enum Outcome {
    UpstreamFails,
    Compared(files::CaseFiles),
    Fails(String),
}

fn check_case(case: &Case, game_data: &GameData) -> Outcome {
    if case.upstream.join("error.txt").exists() {
        return Outcome::UpstreamFails;
    }
    let imported = fs::read_to_string(&case.build)
        .map_err(|err| err.to_string())
        .and_then(|xml| import_build_input(&xml).map_err(|err| err.to_string()))
        .and_then(|mut doc| {
            settle_imported_build(&mut doc, game_data).map_err(|err| err.to_string())?;
            Ok(doc)
        });
    match imported.and_then(|doc| files::compare_case(&doc, game_data, &case.upstream)) {
        Ok(files) => Outcome::Compared(files),
        Err(err) => Outcome::Fails(err),
    }
}

/// Compares the build planner files of every case with those of upstream.
///
/// # Errors
///
/// Returns a message when the cases cannot be listed, or a build has no files of upstream.
pub(crate) fn verify_build_export(
    corpus: &Path,
    game_data: &GameData,
    ledger_entries: &Entries,
) -> Result<BuildExportReport, String> {
    let cases = list_cases(corpus)?;
    let outcomes = parallel(&cases, |case| check_case(case, game_data));
    let mut report = BuildExportReport::default();
    let mut failing = Failures::new();
    for (case, outcome) in cases.iter().zip(outcomes) {
        match outcome {
            Outcome::UpstreamFails => report.upstream_failures.push(case.id.clone()),
            Outcome::Fails(err) => {
                let message = format!("{}: {err}", case.id);
                report.case_failures.push(message.clone());
                report.mismatches.push(message);
            }
            Outcome::Compared(files) => {
                report.cases += 1;
                report.files += files.compared;
                report.matched += files.compared - files.differences.len();
                for diff in files.differences {
                    let id = ledger::build_export_entry_id(game_data.game, &case.id, &diff.file);
                    let line = format!("{} {}: {}", case.id, diff.file, diff.detail);
                    report.mismatches.push(line);
                    report.mismatch_details.insert(id.clone(), diff.detail);
                    // A build planner file has no output keys.
                    failing.insert(id, BTreeSet::new());
                }
            }
        }
    }
    report.ledger = ledger::compare(&failing, ledger_entries);
    Ok(report)
}

/// Describes how one build planner file (`<game>/build-export/<case>/<file>`) differs from
/// upstream.
///
/// # Errors
///
/// Returns a message if the ID is invalid, the case is not found, or the case fails to load.
pub(crate) fn diff_build_export(
    corpus: &Path,
    id: &str,
    game_data: &GameData,
) -> Result<String, String> {
    let prefix = format!("{}/build-export/", game_data.game);
    let rest = id
        .strip_prefix(&prefix)
        .ok_or_else(|| format!("invalid build planner entry '{id}'"))?;
    let (case_id, file) = rest
        .split_once('/')
        .ok_or_else(|| format!("invalid build planner entry '{id}'"))?;
    let case = list_cases(corpus)?
        .into_iter()
        .find(|c| c.id == case_id)
        .ok_or_else(|| format!("build planner case '{case_id}' not found"))?;
    match check_case(&case, game_data) {
        Outcome::UpstreamFails => Ok(format!("{case_id}: upstream fails on this build")),
        Outcome::Fails(err) => Err(format!("{case_id}: {err}")),
        Outcome::Compared(files) => {
            if let Some(diff) = files.differences.into_iter().find(|d| d.file == file) {
                Ok(format!("{case_id} {}: {}", diff.file, diff.detail))
            } else {
                Ok(format!("{case_id} {file}: matches upstream"))
            }
        }
    }
}
