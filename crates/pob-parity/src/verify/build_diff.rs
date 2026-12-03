//! Per-key listing of the mismatched and unimplemented stats of one corpus build.

use std::fmt::Write as _;
use std::path::{Path, PathBuf};

use pob_app::GameBundle;
use pob_core::Game;

use super::evaluate_output;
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
    /// Restricts the lookup to one game.
    pub game: Option<Game>,
    /// Looks in `<corpus>/synthetic` instead of the real builds of the corpus.
    pub synthetic: bool,
}

/// Whether `<root>/<game>/builds/<build_id>.xml` exists.
fn holds_build(root: &Path, game: Game, build_id: &str) -> bool {
    root.join(game.as_str())
        .join("builds")
        .join(format!("{build_id}.xml"))
        .is_file()
}

/// Tells the user to flip `--synthetic` when the other corpus part holds the build.
fn other_part_hint(
    corpus: &Path,
    build_id: &str,
    game_filter: Option<Game>,
    synthetic: bool,
) -> &'static str {
    let other_root = if synthetic {
        corpus.to_path_buf()
    } else {
        corpus.join("synthetic")
    };
    let held = [Game::Poe1, Game::Poe2].into_iter().any(|game| {
        game_filter.is_none_or(|wanted| wanted == game) && holds_build(&other_root, game, build_id)
    });
    match (held, synthetic) {
        (false, _) => "",
        (true, true) => "; a real build has this id, so omit --synthetic",
        (true, false) => "; a synthetic build has this id, so pass --synthetic",
    }
}

/// Finds the game directory that holds the build. The lookup covers the real builds of the
/// corpus, or the synthetic builds with `synthetic`, so a real and a synthetic build with the same
/// id never clash. A build id that both games hold needs `--game`.
fn locate_build(
    corpus: &Path,
    build_id: &str,
    game_filter: Option<Game>,
    synthetic: bool,
) -> Result<(Game, PathBuf), String> {
    if build_id.is_empty() || build_id.contains(['/', '\\']) || build_id.contains("..") {
        return Err(format!(
            "build id '{build_id}' must be a file stem without path separators"
        ));
    }
    let root = if synthetic {
        corpus.join("synthetic")
    } else {
        corpus.to_path_buf()
    };
    let mut found = Vec::new();
    for game in [Game::Poe1, Game::Poe2] {
        if game_filter.is_none_or(|wanted| wanted == game) && holds_build(&root, game, build_id) {
            found.push((game, root.join(game.as_str())));
        }
    }
    match found.len() {
        0 => Err(format!(
            "build '{build_id}' not found in the {} builds under {}{}",
            if synthetic { "synthetic" } else { "real" },
            corpus.display(),
            other_part_hint(corpus, build_id, game_filter, synthetic)
        )),
        1 => found.pop().ok_or_else(String::new),
        _ => {
            let candidates: Vec<String> = found
                .iter()
                .map(|(_, dir)| dir.display().to_string())
                .collect();
            Err(format!(
                "build '{build_id}' exists for both games; pass --game poe1|poe2 to pick one: {}",
                candidates.join(", ")
            ))
        }
    }
}

/// Calculates one build and lists its mismatched and unimplemented keys.
///
/// # Errors
///
/// Returns a message if the build, its golden file, or the game data cannot be loaded, or if the
/// calculation fails.
pub fn diff_build(options: &DiffOptions) -> Result<String, String> {
    let (game, dir) = locate_build(
        &options.corpus,
        &options.build_id,
        options.game,
        options.synthetic,
    )?;
    let bundle = GameBundle::load_from_dir(game, &options.data).map_err(|e| e.to_string())?;
    let golden = GoldenSnapshot::from_path(
        &dir.join("golden")
            .join(format!("{}.json", options.build_id)),
    )?;
    let build_path = dir.join("builds").join(format!("{}.xml", options.build_id));
    let (actual, warnings) =
        evaluate_output(&build_path, &bundle).map_err(|(_, message)| message)?;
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

    fn corpus_with(dirs: &[&str], build_id: &str) -> Result<PathBuf, std::io::Error> {
        let corpus = std::env::temp_dir().join(format!(
            "pobrs-locate-{}-{}",
            std::process::id(),
            dirs.join("-").replace('/', "_")
        ));
        let _ = std::fs::remove_dir_all(&corpus);
        for dir in dirs {
            let builds = corpus.join(dir).join("builds");
            std::fs::create_dir_all(&builds)?;
            std::fs::write(builds.join(format!("{build_id}.xml")), "")?;
        }
        Ok(corpus)
    }

    #[test]
    fn ambiguous_build_id_lists_the_candidates_and_game_picks_one() -> Result<(), std::io::Error> {
        let corpus = corpus_with(&["poe1", "poe2"], "bare_ranger")?;
        let err = locate_build(&corpus, "bare_ranger", None, false)
            .err()
            .unwrap_or_default();
        assert!(err.contains("--game"), "{err}");
        assert!(err.contains("poe1") && err.contains("poe2"), "{err}");
        let (game, _) = locate_build(&corpus, "bare_ranger", Some(Game::Poe2), false)
            .map_err(std::io::Error::other)?;
        assert_eq!(game, Game::Poe2);
        Ok(())
    }

    #[test]
    fn synthetic_flag_picks_the_synthetic_copy_of_a_real_build_id() -> Result<(), std::io::Error> {
        let corpus = corpus_with(&["poe1", "synthetic/poe1"], "dup")?;
        let (_, real) = locate_build(&corpus, "dup", None, false).map_err(std::io::Error::other)?;
        assert_eq!(real, corpus.join("poe1"));
        let (_, synthetic) =
            locate_build(&corpus, "dup", None, true).map_err(std::io::Error::other)?;
        assert_eq!(synthetic, corpus.join("synthetic").join("poe1"));
        Ok(())
    }

    #[test]
    fn missing_build_hints_at_the_other_corpus_part() -> Result<(), std::io::Error> {
        let corpus = corpus_with(&["synthetic/poe1"], "only_synthetic")?;
        let err = locate_build(&corpus, "only_synthetic", None, false)
            .err()
            .unwrap_or_default();
        assert!(err.contains("pass --synthetic"), "{err}");
        let corpus = corpus_with(&["poe1"], "only_real")?;
        let err = locate_build(&corpus, "only_real", None, true)
            .err()
            .unwrap_or_default();
        assert!(err.contains("omit --synthetic"), "{err}");
        let err = locate_build(&corpus, "nothing", None, false)
            .err()
            .unwrap_or_default();
        assert!(!err.contains("--synthetic"), "{err}");
        Ok(())
    }

    #[test]
    fn build_ids_with_path_separators_are_rejected() {
        for id in ["../x", "a/b", "a\\b", ""] {
            let err = locate_build(Path::new("/nonexistent"), id, None, false).err();
            assert!(err.is_some_and(|e| e.contains("path separators")), "{id}");
        }
    }
}
