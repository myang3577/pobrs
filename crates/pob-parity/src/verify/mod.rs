//! End-to-end verification of the calculation engines against the parity corpus.

mod build_diff;
mod markdown;
mod report;
mod round_trip;

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

use pob_app::{GameBundle, UnifiedCalcOutput, evaluate_build};
use pob_core::Game;
use pob_core::build_xml::BuildDocument;

use crate::diff::{MismatchKind, compare_snapshot};
use crate::matrix::verify_matrix;
use crate::snapshot::{GoldenSnapshot, StatValue};

pub use build_diff::{DiffOptions, diff_build, format_diff};
pub use markdown::render_markdown;
pub use report::{
    BuildFailure, BuildVerify, CorpusKind, FailureStage, GameVerifyReport, KeyAccuracy,
    KeyMismatchCount, VerifyReport,
};

use report::{BuildTally, KeyTally};

/// Inputs of [`verify_corpus`].
#[derive(Debug, Clone)]
pub struct VerifyOptions {
    /// Root of the `pobrs-parity` checkout.
    pub corpus: PathBuf,
    /// Directory with the exported game data files.
    pub data: PathBuf,
    /// Directory of the effect matrix ledger.
    pub ledger: PathBuf,
}

/// Verifies the real and synthetic corpus builds and the effect matrix of both games.
///
/// Builds that fail to parse, calculate, load their golden file, or keep their data on a save are
/// recorded in the report.
///
/// # Errors
///
/// Returns a message if a game bundle, a corpus directory, or the ledger cannot be read.
pub fn verify_corpus(options: &VerifyOptions) -> Result<VerifyReport, String> {
    let bundles = [Game::Poe1, Game::Poe2]
        .iter()
        .map(|&game| GameBundle::load_from_dir(game, &options.data).map_err(|e| e.to_string()))
        .collect::<Result<Vec<_>, _>>()?;
    let mut games = Vec::new();
    for kind in [CorpusKind::Real, CorpusKind::Synthetic] {
        for bundle in &bundles {
            games.push(verify_game(bundle, kind, options)?);
        }
    }
    let matrix = bundles
        .iter()
        .map(|bundle| verify_matrix(&options.corpus, &options.ledger, bundle))
        .collect::<Result<Vec<_>, _>>()?;
    Ok(VerifyReport::new(games, matrix))
}

fn verify_game(
    bundle: &GameBundle,
    kind: CorpusKind,
    options: &VerifyOptions,
) -> Result<GameVerifyReport, String> {
    let game_dir = match kind {
        CorpusKind::Real => options.corpus.join(bundle.game.as_str()),
        CorpusKind::Synthetic => options.corpus.join("synthetic").join(bundle.game.as_str()),
    };
    let mut report = GameVerifyReport::new(bundle.game, kind);
    let builds = list_builds(&game_dir.join("builds"))?;
    let golden_dir = game_dir.join("golden");
    for path in &builds {
        let build_id = file_stem(path);
        let golden_path = golden_dir.join(format!("{build_id}.json"));
        match verify_build(path, &golden_path, bundle) {
            Ok(tally) => report.add_build(build_id, &tally),
            Err(failure) => report.add_failure(build_id, failure),
        }
    }
    // A golden file without a build means the build was lost or renamed. A build without a golden
    // file fails above.
    let build_ids: BTreeSet<String> = builds.iter().map(|path| file_stem(path)).collect();
    let orphans: Vec<String> = list_files(&golden_dir, "json")?
        .iter()
        .filter(|path| !build_ids.contains(&file_stem(path)))
        .map(|path| path.display().to_string())
        .collect();
    if !orphans.is_empty() {
        return Err(format!(
            "golden files without a build in {}: {}",
            game_dir.join("builds").display(),
            orphans.join(", ")
        ));
    }
    report.finish();
    Ok(report)
}

fn file_stem(path: &Path) -> String {
    path.file_stem()
        .map_or_else(String::new, |s| s.to_string_lossy().into_owned())
}

/// Lists the `.xml` files of a directory in name order. A directory without builds is an error.
pub(crate) fn list_builds(dir: &Path) -> Result<Vec<PathBuf>, String> {
    let paths = list_files(dir, "xml")?;
    if paths.is_empty() {
        return Err(format!("no .xml builds in {}", dir.display()));
    }
    Ok(paths)
}

/// Lists the files of a directory with an extension in name order.
fn list_files(dir: &Path, extension: &str) -> Result<Vec<PathBuf>, String> {
    let read_error = |err: std::io::Error| format!("failed to read {}: {err}", dir.display());
    let mut paths = Vec::new();
    for entry in fs::read_dir(dir).map_err(read_error)? {
        let path = entry.map_err(read_error)?.path();
        if path.extension().is_some_and(|ext| ext == extension) {
            paths.push(path);
        }
    }
    paths.sort();
    Ok(paths)
}

/// Stage and message of a build that could not be compared.
pub(crate) type Failure = (FailureStage, String);

fn verify_build(
    build_path: &Path,
    golden_path: &Path,
    bundle: &GameBundle,
) -> Result<BuildTally, Failure> {
    let golden = GoldenSnapshot::from_path(golden_path).map_err(|e| (FailureStage::Golden, e))?;
    let (actual, warnings) = evaluate_output(build_path, bundle)?;
    round_trip::check_build(build_path, bundle).map_err(|e| (FailureStage::RoundTrip, e))?;
    Ok(compare_output(&golden, &actual, warnings.len()))
}

/// Calculates a build. It returns the stat values and the calculation warnings.
pub(super) fn evaluate_output(
    build_path: &Path,
    bundle: &GameBundle,
) -> Result<(BTreeMap<String, StatValue>, Vec<String>), Failure> {
    let xml = fs::read_to_string(build_path).map_err(|e| {
        (
            FailureStage::Parse,
            format!("{}: {e}", build_path.display()),
        )
    })?;
    evaluate_xml(&xml, bundle)
}

/// Calculates a build file. It returns the stat values and the calculation warnings.
pub(crate) fn evaluate_xml(
    xml: &str,
    bundle: &GameBundle,
) -> Result<(BTreeMap<String, StatValue>, Vec<String>), Failure> {
    let doc = BuildDocument::parse(xml).map_err(|e| (FailureStage::Parse, e.to_string()))?;
    let output = evaluate_build(&doc, bundle).map_err(|e| (FailureStage::Calc, e.to_string()))?;
    Ok((actual_values(&output), output.warnings.clone()))
}

/// Converts calculated stats to golden stat values. It keeps non-finite numbers.
fn actual_values(output: &UnifiedCalcOutput) -> BTreeMap<String, StatValue> {
    let numbers = output
        .stats
        .iter()
        .map(|(k, v)| (k.clone(), StatValue::Number(*v)));
    let flags = output
        .flags
        .iter()
        .map(|(k, v)| (k.clone(), StatValue::Bool(*v)));
    let strings = output
        .strings
        .iter()
        .map(|(k, v)| (k.clone(), StatValue::Text(v.clone())));
    numbers.chain(flags).chain(strings).collect()
}

/// Returns `true` when both values are identical, not only within tolerance.
fn is_exact(expected: &StatValue, actual: &StatValue) -> bool {
    match (expected, actual) {
        (StatValue::Number(e), StatValue::Number(a)) => (e - a).abs() <= 0.0,
        _ => expected == actual,
    }
}

fn compare_output(
    golden: &GoldenSnapshot,
    actual: &BTreeMap<String, StatValue>,
    warnings: usize,
) -> BuildTally {
    let report = compare_snapshot(golden, actual);
    let mismatched_keys: BTreeSet<&str> =
        report.mismatches.iter().map(|m| m.key.as_str()).collect();
    let mut keys = BTreeMap::new();
    let mut exact = 0;
    for (key, expected) in &golden.output {
        let tally = keys.entry(key.clone()).or_insert_with(KeyTally::default);
        let Some(value) = actual.get(key) else {
            continue;
        };
        tally.emitted = true;
        let mismatched = mismatched_keys.contains(key.as_str());
        tally.matched = !mismatched;
        exact += usize::from(!mismatched && is_exact(expected, value));
    }
    let unimplemented = report
        .mismatches
        .iter()
        .filter(|m| m.kind == MismatchKind::Missing)
        .count();
    BuildTally {
        golden_keys: report.total_keys,
        exact,
        within_tolerance: report.matched_keys - exact,
        mismatched: report.covered_keys - report.matched_keys,
        unimplemented,
        extra: actual
            .keys()
            .filter(|k| !golden.output.contains_key(*k))
            .count(),
        warnings,
        keys,
    }
}
