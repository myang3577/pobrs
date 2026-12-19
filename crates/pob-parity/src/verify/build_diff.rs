//! Per-key listing of the mismatched and unimplemented stats of one corpus build.

use std::fmt::Write as _;
use std::path::{Path, PathBuf};

use pob_build::GameData;
use pob_core::Game;

use super::{evaluate_output, round_trip};
use crate::build_export::diff_build_export;
use crate::diff::{BuildParityReport, MismatchKind, compare_snapshot};
use crate::ledger::{self, EntryKind};
use crate::matrix::{diff_case, is_case_id};
use crate::snapshot::{GoldenSnapshot, StatValue};

/// Inputs of [`diff_build`].
#[derive(Debug, Clone)]
pub struct DiffOptions {
    /// Root of the `pobrs-parity` checkout.
    pub corpus: PathBuf,
    /// Directory with the exported game data files.
    pub data: PathBuf,
    /// Corpus path without extension or the builds directory, or the ID of a matrix case.
    pub build_id: String,
}

fn locate_build(corpus: &Path, build_id: &str) -> Result<(Game, PathBuf, String), String> {
    let parts: Vec<_> = build_id.split('/').collect();
    let (synthetic, game, id) = match parts.as_slice() {
        [game, id] | [game, "builds" | "saved", id] => (false, *game, *id),
        ["synthetic", game, id] | [game, "builds" | "saved", "synthetic", id] => (true, *game, *id),
        _ => return Err(format!("invalid build path '{build_id}'")),
    };
    if id.is_empty()
        || id == "."
        || id == ".."
        || Path::new(id)
            .extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case("xml"))
        || id.contains('\\')
    {
        return Err(format!("invalid build path '{build_id}'"));
    }
    let game = match game {
        "poe1" => Game::Poe1,
        "poe2" => Game::Poe2,
        _ => return Err(format!("invalid build path '{build_id}'")),
    };
    let root = if synthetic {
        corpus.join("synthetic")
    } else {
        corpus.to_path_buf()
    };
    let dir = root.join(game.as_str());
    if !dir.join("builds").join(format!("{id}.xml")).is_file() {
        return Err(format!(
            "build '{build_id}' not found in {}",
            corpus.display()
        ));
    }
    Ok((game, dir, id.to_owned()))
}

/// Calculates one build, build planner file, or matrix case and lists its differences from
/// upstream.
///
/// # Errors
///
/// Returns a message if the build, its golden file, or the game data cannot be loaded, or if the
/// calculation fails.
pub fn diff_build(options: &DiffOptions) -> Result<String, String> {
    if ledger::entry_kind(&options.build_id) == EntryKind::BuildExport {
        let game = match options.build_id.split('/').next() {
            Some("poe1") => Game::Poe1,
            Some("poe2") => Game::Poe2,
            _ => {
                return Err(format!(
                    "invalid build planner entry '{}'",
                    options.build_id
                ));
            }
        };
        let game_data = GameData::load_from_dir(game, &options.data).map_err(|e| e.to_string())?;
        return diff_build_export(&options.corpus, &options.build_id, &game_data);
    }
    if is_case_id(&options.build_id) {
        let game = match options.build_id.split('/').next() {
            Some("poe1") => Game::Poe1,
            Some("poe2") => Game::Poe2,
            _ => return Err(format!("invalid case ID '{}'", options.build_id)),
        };
        let game_data = GameData::load_from_dir(game, &options.data).map_err(|e| e.to_string())?;
        return diff_case(&options.corpus, &options.build_id, &game_data);
    }
    let (game, dir, id) = locate_build(&options.corpus, &options.build_id)?;
    let game_data = GameData::load_from_dir(game, &options.data).map_err(|e| e.to_string())?;
    let golden = GoldenSnapshot::from_path(&dir.join("golden").join(format!("{id}.json")))?;
    let build_path = dir.join("builds").join(format!("{id}.xml"));
    let (actual, warnings) =
        evaluate_output(&build_path, &game_data).map_err(|(_, message)| message)?;
    let report = compare_snapshot(&golden, &actual);
    let mut text = format_diff(&report);
    if let Err((_, err)) = round_trip::check_build(&build_path, &game_data) {
        let _ = write!(text, "\nround-trip: {err}");
    }
    let saved_path = dir.join("saved").join(format!("{id}.xml"));
    if saved_path.exists() {
        match round_trip::check_upstream_save(&build_path, &saved_path, &game_data) {
            Ok(Some(diff)) => {
                let _ = write!(text, "\nupstream-save: {diff}");
            }
            Ok(None) => {}
            Err((_, err)) => return Err(err),
        }
    }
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

/// Formats `key | ours | golden | status` lines.
#[must_use]
pub fn format_diff(report: &BuildParityReport) -> String {
    let mut out = String::from("key | ours | golden | status\n");
    let mut shown = 0_usize;
    for mismatch in &report.mismatches {
        let (ours, status) = match (&mismatch.kind, &mismatch.actual) {
            (MismatchKind::Missing, _) | (_, None) => ("-".to_owned(), "unimplemented"),
            (_, Some(actual)) => (show(actual), "mismatch"),
        };
        shown += 1;
        let _ = writeln!(
            out,
            "{} | {ours} | {} | {status}",
            mismatch.key,
            mismatch
                .expected
                .as_ref()
                .map_or_else(|| "-".to_owned(), show)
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
            expected: Some(StatValue::Number(expected)),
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
        let text = format_diff(&report());
        assert!(text.contains("ColdResist | -55 | -27 | mismatch\n"));
        assert!(text.contains("TotalDPS | - | 100 | unimplemented\n"));
        assert!(text.ends_with("3 of 3 differing keys shown (10 golden keys)"));
    }

    #[test]
    fn resolves_real_and_synthetic_paths() -> Result<(), Box<dyn std::error::Error>> {
        let root = std::env::temp_dir().join(format!("pobrs-diff-{}", std::process::id()));
        for dir in ["poe1", "poe2", "synthetic/poe1", "synthetic/poe2"] {
            let builds = root.join(dir).join("builds");
            std::fs::create_dir_all(&builds)?;
            std::fs::write(builds.join("example.v1.xml"), "")?;
            let path = format!("{dir}/example.v1");
            let (game, found, id) = locate_build(&root, &path)?;
            assert_eq!(found, root.join(dir));
            assert_eq!(game.as_str(), dir.rsplit('/').next().ok_or("missing game")?);
            assert_eq!(id, "example.v1");
        }
        for (ledger_id, expected_dir) in [
            ("poe2/builds/example.v1", "poe2"),
            ("poe2/saved/example.v1", "poe2"),
            ("poe2/builds/synthetic/example.v1", "synthetic/poe2"),
            ("poe2/saved/synthetic/example.v1", "synthetic/poe2"),
        ] {
            let (game, found, id) = locate_build(&root, ledger_id)?;
            assert_eq!(game, Game::Poe2);
            assert_eq!(found, root.join(expected_dir));
            assert_eq!(id, "example.v1");
        }
        assert!(locate_build(&root, "poe1/missing").is_err());
        std::fs::remove_dir_all(root)?;
        Ok(())
    }

    #[test]
    fn rejects_invalid_paths() {
        for id in ["../x", "poe1/../x", "poe1/x.xml", "poe3/x", "x"] {
            assert!(locate_build(Path::new("/nonexistent"), id).is_err(), "{id}");
        }
    }
}
