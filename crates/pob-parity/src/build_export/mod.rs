//! The build planner files (`.build`) of the `PoE` 2 builds of the corpus and of their edited
//! copies, against the files of upstream.
//!
//! `build-export/poe2/edited/` has the edited copies of the corpus builds, as `<build>.<edit>.xml`.
//! `build-export/poe2/upstream/<case>/` has the files of upstream for the build `<case>` of
//! `poe2/builds/` or `build-export/poe2/edited/`, or `error.txt` when upstream fails on it.
//! `tools/parity/capture_build_export.sh` writes them.

mod files;

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

use pob_app::{GameBundle, import_build_input, settle_imported_build};
use serde::{Deserialize, Serialize};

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
    /// One line for each file that differs, or each case that `pobrs` fails on.
    pub mismatches: Vec<String>,
}

impl BuildExportReport {
    /// Returns `true` when every file is the same as that of upstream.
    #[must_use]
    pub const fn is_clean(&self) -> bool {
        self.mismatches.is_empty()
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

fn check_case(case: &Case, bundle: &GameBundle) -> Outcome {
    if case.upstream.join("error.txt").exists() {
        return Outcome::UpstreamFails;
    }
    let imported = fs::read_to_string(&case.build)
        .map_err(|err| err.to_string())
        .and_then(|xml| import_build_input(&xml).map_err(|err| err.to_string()))
        .and_then(|mut doc| {
            settle_imported_build(&mut doc, bundle).map_err(|err| err.to_string())?;
            Ok(doc)
        });
    match imported.and_then(|doc| files::compare_case(&doc, bundle, &case.upstream)) {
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
    bundle: &GameBundle,
) -> Result<BuildExportReport, String> {
    let cases = list_cases(corpus)?;
    let outcomes = parallel(&cases, |case| check_case(case, bundle));
    let mut report = BuildExportReport::default();
    for (case, outcome) in cases.iter().zip(outcomes) {
        match outcome {
            Outcome::UpstreamFails => report.upstream_failures.push(case.id.clone()),
            Outcome::Fails(err) => report.mismatches.push(format!("{}: {err}", case.id)),
            Outcome::Compared(files) => {
                report.cases += 1;
                report.files += files.compared;
                report.matched += files.compared - files.differences.len();
                let differences = files.differences.into_iter();
                report
                    .mismatches
                    .extend(differences.map(|line| format!("{} {line}", case.id)));
            }
        }
    }
    Ok(report)
}
