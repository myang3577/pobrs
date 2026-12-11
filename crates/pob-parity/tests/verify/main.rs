//! `verify` on small temporary corpora for both games.

use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};

use pob_core::Game;
use pob_parity::cli;
use pob_parity::verify::{CorpusKind, FailureStage, VerifyOptions, render_markdown, verify_corpus};
use serde_json::Value;

#[path = "../common/mod.rs"]
mod common;
mod fixture;
mod matrix;

use common::TempDir;
use fixture::{both_games_fixture, build_xml, write_json};

type TestResult = Result<(), Box<dyn std::error::Error>>;

fn options(corpus: &Path, data: &Path) -> VerifyOptions {
    VerifyOptions {
        corpus: corpus.to_path_buf(),
        data: data.to_path_buf(),
        ledger: data.with_file_name("ledger"),
    }
}

#[test]
fn verifies_both_games() -> TestResult {
    let (_dir, corpus, data) = both_games_fixture("both")?;
    let report = verify_corpus(&options(&corpus, &data))?;

    assert_eq!(report.games.len(), 4);
    assert!(!report.is_clean());
    for game in &report.games[..2] {
        assert_eq!(game.build_count, 3);
        assert_eq!(game.evaluated_builds, 1);
        assert_eq!((game.parse_failures, game.golden_failures), (1, 1));
        assert_eq!(game.calc_failures, 0);
        assert_eq!(game.golden_keys, 3);
        assert_eq!(game.exact_keys, 1);
        assert_eq!(game.mismatched_keys, 1);
        assert_eq!(game.unimplemented_keys, 1);
        assert!(game.extra_keys > 0);
        // One of three golden keys matches in the one evaluated build. The parse failure counts 0.
        assert!((game.mean_coverage - 1.0 / 6.0).abs() < 1e-9);
        let stages: Vec<_> = game
            .failures
            .iter()
            .map(|f| (f.build_id.as_str(), f.stage))
            .collect();
        assert_eq!(
            stages,
            [
                ("b_broken", FailureStage::Parse),
                ("c_no_golden", FailureStage::Golden)
            ]
        );
        let life = game
            .key_accuracy
            .iter()
            .find(|k| k.key == "Life")
            .ok_or("no Life row")?;
        assert_eq!(
            (life.golden_builds, life.emitted_builds, life.matched_builds),
            (1, 1, 1)
        );
        assert_eq!(game.top_mismatches.len(), 1);
        assert_eq!(game.top_mismatches[0].key, "Mana");
    }
    let markdown = render_markdown(&report);
    assert!(markdown.contains("| poe1 | 3 | 1 | 0 | 1 |"));
    assert!(markdown.contains("| Life | 1 | 1 | 1 | 100.0% |"));
    assert!(markdown.contains("| Mana | 1 |"));
    assert_eq!(
        markdown,
        render_markdown(&verify_corpus(&options(&corpus, &data))?)
    );
    Ok(())
}

#[test]
fn reports_missing_game_data() -> TestResult {
    let dir = TempDir::new("missing")?;
    let err = verify_corpus(&options(&dir.0, &dir.0));
    assert!(
        err.is_err_and(
            |message| message.contains("game-data-poe1") || message.contains("tree-poe1")
        )
    );
    Ok(())
}

#[test]
fn reports_real_and_synthetic_sections() -> TestResult {
    let (_dir, corpus, data) = both_games_fixture("sections")?;
    let report = verify_corpus(&options(&corpus, &data))?;
    let sections: Vec<_> = report
        .games
        .iter()
        .map(|g| (g.label(), g.corpus, g.build_count, g.evaluated_builds))
        .collect();
    assert_eq!(
        sections,
        [
            ("poe1".to_owned(), CorpusKind::Real, 3, 1),
            ("poe2".to_owned(), CorpusKind::Real, 3, 1),
            ("poe1-synthetic".to_owned(), CorpusKind::Synthetic, 1, 1),
            ("poe2-synthetic".to_owned(), CorpusKind::Synthetic, 1, 1),
        ]
    );
    assert!(!report.games[2].is_clean());
    let markdown = render_markdown(&report);
    assert!(markdown.contains("| poe2-synthetic | 1 | 0 | 0 | 0 |"));
    assert!(markdown.contains("## poe1-synthetic"));
    Ok(())
}

/// The sections of the fixture: the corpus directory of each one.
fn section_roots(corpus: &Path) -> Vec<PathBuf> {
    let mut roots = Vec::new();
    for game in [Game::Poe1, Game::Poe2] {
        roots.push(corpus.join(game.as_str()));
        roots.push(corpus.join("synthetic").join(game.as_str()));
    }
    roots
}

#[test]
fn fails_when_a_section_has_no_build() -> TestResult {
    for index in 0..4 {
        let (_dir, corpus, data) = both_games_fixture("empty")?;
        let root = &section_roots(&corpus)[index];
        for entry in fs::read_dir(root.join("builds"))? {
            fs::remove_file(entry?.path())?;
        }
        let err = verify_corpus(&options(&corpus, &data))
            .err()
            .ok_or("verify passed")?;
        assert!(err.contains("no .xml builds"), "{err}");
        assert!(
            err.contains(&root.join("builds").display().to_string()),
            "{err}"
        );
    }
    Ok(())
}

#[test]
fn fails_when_a_golden_file_has_no_build() -> TestResult {
    let (_dir, corpus, data) = both_games_fixture("orphan")?;
    let root = corpus.join("synthetic").join("poe2");
    fs::remove_file(root.join("builds/a_good.xml"))?;
    // Another build keeps the section from being empty.
    fs::write(root.join("builds/d_other.xml"), build_xml(Game::Poe2))?;
    let err = verify_corpus(&options(&corpus, &data))
        .err()
        .ok_or("verify passed")?;
    assert!(err.contains("golden files without a build"), "{err}");
    assert!(err.contains("a_good.json"), "{err}");
    assert!(!err.contains("b_broken.json"), "{err}");
    Ok(())
}

#[test]
fn fails_when_the_build_directory_is_unreadable() -> TestResult {
    let (_dir, corpus, data) = both_games_fixture("unreadable")?;
    let builds = corpus.join("poe1/builds");
    fs::remove_dir_all(&builds)?;
    fs::write(&builds, "not a directory")?;
    let err = verify_corpus(&options(&corpus, &data))
        .err()
        .ok_or("verify passed")?;
    assert!(err.contains(&builds.display().to_string()), "{err}");
    Ok(())
}

fn args(list: &[&str]) -> Vec<OsString> {
    list.iter().map(OsString::from).collect()
}

#[test]
fn cli_fails_on_mismatches_and_accepts_clean_builds() -> TestResult {
    let (_dir, corpus, data) = both_games_fixture("cli")?;
    for game in [Game::Poe1, Game::Poe2] {
        let root = corpus.join(game.as_str());
        fs::remove_file(root.join("builds/b_broken.xml"))?;
        fs::remove_file(root.join("builds/c_no_golden.xml"))?;
        fs::remove_file(root.join("golden/b_broken.json"))?;
    }
    let ledger = data.with_file_name("ledger");
    let [corpus_arg, data_arg, ledger_arg] = [&corpus, &data, &ledger].map(|p| p.to_string_lossy());
    let base = [
        "verify",
        "--corpus",
        &corpus_arg,
        "--data",
        &data_arg,
        "--ledger",
        &ledger_arg,
    ];
    let outcome = cli::run(&args(&base))?;
    assert!(!outcome.success);
    assert!(outcome.text.contains("poe1-synthetic"));
    for root in section_roots(&corpus) {
        let path = root.join("golden/a_good.json");
        let mut snapshot: Value = serde_json::from_str(&fs::read_to_string(&path)?)?;
        let output = snapshot["output"].as_object_mut().ok_or("missing output")?;
        output.remove("Mana");
        output.remove("NotCalculatedYet");
        write_json(&path, &snapshot)?;
    }
    assert!(cli::run(&args(&base))?.success);
    Ok(())
}

#[test]
fn cli_rejects_removed_and_missing_arguments() {
    for list in [
        vec![],
        vec!["verify", "--data", "x"],
        vec!["verify", "--corpus", "a", "--data", "b"],
        vec!["verify", "--game", "poe1"],
        vec!["bench", "--corpus", "a", "--data", "b"],
        vec!["self-check", "x"],
    ] {
        assert!(cli::run(&args(&list)).is_err());
    }
}
