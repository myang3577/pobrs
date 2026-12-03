//! Per-key listing of the mismatched and unimplemented stats of one corpus build.

use std::fmt::Write as _;
use std::path::{Path, PathBuf};

use pob_app::GameBundle;
use pob_core::Game;

use super::evaluate_actual;
use crate::diff::{BuildParityReport, MismatchKind, ParityTolerance, compare_snapshot};
use crate::snapshot::{GoldenSnapshot, StatValue};

/// Inputs of [`diff_build`].
#[derive(Debug, Clone)]
pub struct DiffOptions {
    /// Root of the `pobrs-parity` checkout.
    pub corpus: PathBuf,
    /// Directory with the exported game data files.
    pub data: PathBuf,
    /// Build identifier (the file stem of the build XML).
    pub build_id: String,
    /// Case-insensitive substring that a key must contain.
    pub filter: Option<String>,
}

/// Finds the game directory that holds the build. It checks real builds before synthetic builds.
fn locate_build(corpus: &Path, build_id: &str) -> Result<(Game, PathBuf), String> {
    let roots = [corpus.to_path_buf(), corpus.join("synthetic")];
    for root in &roots {
        for game in [Game::Poe1, Game::Poe2] {
            let dir = root.join(game.as_str());
            if dir.join("builds").join(format!("{build_id}.xml")).is_file() {
                return Ok((game, dir));
            }
        }
    }
    Err(format!(
        "build '{build_id}' not found under {}",
        corpus.display()
    ))
}

/// Calculates one build and lists its mismatched and unimplemented keys.
///
/// # Errors
///
/// Returns a message if the build, its golden file, or the game data cannot be loaded, or if the
/// calculation fails.
pub fn diff_build(options: &DiffOptions) -> Result<String, String> {
    let (game, dir) = locate_build(&options.corpus, &options.build_id)?;
    let bundle = GameBundle::load_from_dir(game, &options.data).map_err(|e| e.to_string())?;
    let golden = GoldenSnapshot::from_path(
        &dir.join("golden")
            .join(format!("{}.json", options.build_id)),
    )?;
    let build_path = dir.join("builds").join(format!("{}.xml", options.build_id));
    let (actual, warnings) =
        evaluate_actual(&build_path, &bundle).map_err(|(_, message)| message)?;
    let report = compare_snapshot(&golden, &actual, ParityTolerance::default());
    let mut text = format_diff(&report, options.filter.as_deref());
    for warning in &warnings {
        let _ = write!(text, "\nwarning: {warning}");
    }
    Ok(text)
}

fn show(value: &StatValue) -> String {
    match value {
        StatValue::Bool(b) => b.to_string(),
        StatValue::Number(n) => n.to_string(),
        StatValue::Text(t) => t.clone(),
    }
}

/// Formats `key | ours | golden | status` lines. The filter is a case-insensitive substring.
#[must_use]
pub fn format_diff(report: &BuildParityReport, filter: Option<&str>) -> String {
    let needle = filter.map(str::to_lowercase);
    let mut out = String::from("key | ours | golden | status\n");
    let mut shown = 0_usize;
    for mismatch in &report.mismatches {
        if needle
            .as_ref()
            .is_some_and(|n| !mismatch.key.to_lowercase().contains(n))
        {
            continue;
        }
        let (ours, status) = match (&mismatch.kind, &mismatch.actual) {
            (MismatchKind::Missing, _) | (_, None) => ("-".to_owned(), "unimplemented"),
            (_, Some(actual)) => (show(actual), "mismatch"),
        };
        shown += 1;
        let _ = writeln!(
            out,
            "{} | {ours} | {} | {status}",
            mismatch.key,
            show(&mismatch.expected)
        );
    }
    let _ = write!(
        out,
        "{shown} of {} differing keys shown ({} golden keys)",
        report.mismatches.len(),
        report.total_keys
    );
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::diff::StatMismatch;

    fn mismatch(key: &str, expected: f64, actual: Option<f64>) -> StatMismatch {
        StatMismatch {
            key: key.to_owned(),
            kind: if actual.is_some() {
                MismatchKind::ValueDiff
            } else {
                MismatchKind::Missing
            },
            expected: StatValue::Number(expected),
            actual: actual.map(StatValue::Number),
        }
    }

    fn report() -> BuildParityReport {
        BuildParityReport {
            build_id: "b".to_owned(),
            total_keys: 10,
            matched_keys: 7,
            covered_keys: 9,
            mismatches: vec![
                mismatch("ColdResist", -27.0, Some(-55.0)),
                mismatch("TotalDPS", 100.0, None),
                mismatch("LightningResist", -76.0, Some(-152.0)),
            ],
        }
    }

    #[test]
    fn lists_all_keys_without_filter() {
        let text = format_diff(&report(), None);
        assert!(text.contains("ColdResist | -55 | -27 | mismatch\n"));
        assert!(text.contains("TotalDPS | - | 100 | unimplemented\n"));
        assert!(text.ends_with("3 of 3 differing keys shown (10 golden keys)"));
    }

    #[test]
    fn filters_case_insensitively() {
        let text = format_diff(&report(), Some("RESIST"));
        assert!(text.contains("ColdResist"));
        assert!(text.contains("LightningResist"));
        assert!(!text.contains("TotalDPS"));
        assert!(text.ends_with("2 of 3 differing keys shown (10 golden keys)"));
    }
}
