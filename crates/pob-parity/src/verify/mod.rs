//! End-to-end verification of the calculation engines against the parity corpus.

mod build_diff;
mod markdown;
mod report;

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

use pob_app::{GameBundle, UnifiedCalcOutput, evaluate_build};
use pob_core::Game;
use pob_core::build_xml::BuildDocument;

use crate::diff::{MismatchKind, ParityTolerance, compare_snapshot};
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
    /// Games to verify, in report order.
    pub games: Vec<Game>,
    /// Also verify the builds in `<corpus>/synthetic/<game>`. They get their own report sections.
    pub include_synthetic: bool,
    /// Numeric comparison tolerance.
    pub tolerance: ParityTolerance,
}

/// Verifies every corpus build of the selected games. With `include_synthetic`, it verifies
/// the synthetic builds of these games after the real builds.
///
/// Builds that fail to parse, calculate, or load their golden file are recorded in the report.
///
/// # Errors
///
/// Returns a message if a game bundle or a corpus directory cannot be read.
pub fn verify_corpus(options: &VerifyOptions) -> Result<VerifyReport, String> {
    let bundles = options
        .games
        .iter()
        .map(|&game| GameBundle::load_from_dir(game, &options.data).map_err(|e| e.to_string()))
        .collect::<Result<Vec<_>, _>>()?;
    let mut kinds = vec![CorpusKind::Real];
    if options.include_synthetic {
        kinds.push(CorpusKind::Synthetic);
    }
    let mut games = Vec::new();
    for kind in kinds {
        for bundle in &bundles {
            games.push(verify_game(bundle, kind, options)?);
        }
    }
    Ok(VerifyReport::new(options.tolerance, games))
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
    for path in list_builds(&game_dir.join("builds"))? {
        let build_id = path
            .file_stem()
            .map_or_else(String::new, |s| s.to_string_lossy().into_owned());
        let golden_path = game_dir.join("golden").join(format!("{build_id}.json"));
        match verify_build(&path, &golden_path, bundle, options.tolerance) {
            Ok(tally) => report.add_build(build_id, &tally),
            Err(failure) => report.add_failure(build_id, failure),
        }
    }
    report.finish();
    Ok(report)
}

/// Lists the `.xml` files of a directory in name order.
fn list_builds(dir: &Path) -> Result<Vec<PathBuf>, String> {
    let entries =
        fs::read_dir(dir).map_err(|err| format!("failed to read {}: {err}", dir.display()))?;
    let mut paths: Vec<PathBuf> = entries
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .filter(|path| path.extension().is_some_and(|ext| ext == "xml"))
        .collect();
    paths.sort();
    Ok(paths)
}

/// Stage and message of a build that could not be compared.
type Failure = (FailureStage, String);

fn verify_build(
    build_path: &Path,
    golden_path: &Path,
    bundle: &GameBundle,
    tolerance: ParityTolerance,
) -> Result<BuildTally, Failure> {
    let golden = GoldenSnapshot::from_path(golden_path).map_err(|e| (FailureStage::Golden, e))?;
    let (actual, warnings) = evaluate_output(build_path, bundle)?;
    Ok(compare_output(&golden, &actual, warnings.len(), tolerance))
}

/// Calculates a build and converts its stats to golden stat values.
fn evaluate_actual(
    build_path: &Path,
    bundle: &GameBundle,
) -> Result<(BTreeMap<String, StatValue>, Vec<String>), Failure> {
    evaluate_output(build_path, bundle)
}

/// Calculates a build. It returns the stat values and the calculation warnings.
fn evaluate_output(
    build_path: &Path,
    bundle: &GameBundle,
) -> Result<(BTreeMap<String, StatValue>, Vec<String>), Failure> {
    let xml = fs::read_to_string(build_path).map_err(|e| {
        (
            FailureStage::Parse,
            format!("{}: {e}", build_path.display()),
        )
    })?;
    let doc = BuildDocument::parse(&xml).map_err(|e| (FailureStage::Parse, e.to_string()))?;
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
    tolerance: ParityTolerance,
) -> BuildTally {
    let report = compare_snapshot(golden, actual, tolerance);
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
