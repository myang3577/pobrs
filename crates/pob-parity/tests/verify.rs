//! `verify` on small temporary corpora for both games.

use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};

use pob_app::{GameBundle, evaluate_build, import_build_input};
use pob_core::Game;
use pob_parity::ParityTolerance;
use pob_parity::cli;
use pob_parity::verify::{CorpusKind, FailureStage, VerifyOptions, render_markdown, verify_corpus};
use serde_json::{Value, json};

mod common;

use common::TempDir;

type TestResult = Result<(), Box<dyn std::error::Error>>;

fn write_json(path: &Path, value: &Value) -> TestResult {
    fs::create_dir_all(path.parent().ok_or("no parent")?)?;
    fs::write(path, serde_json::to_string(value)?)?;
    Ok(())
}

fn build_xml(game: Game) -> String {
    let (root, class) = match game {
        Game::Poe1 => ("PathOfBuilding", "Marauder"),
        Game::Poe2 => ("PathOfBuilding2", "Sorceress"),
    };
    format!(
        "<{root}><Build level=\"20\" className=\"{class}\" mainSocketGroup=\"1\"/>\
         <Tree activeSpec=\"1\"><Spec classId=\"1\" nodes=\"\"/></Tree></{root}>"
    )
}

/// Writes the minimal game data files of a game.
fn write_data(dir: &Path, game: Game) -> TestResult {
    let version = pob_data_gen::default_tree_version(game);
    let class = json!({"id": 1, "name": if game == Game::Poe1 { "Marauder" } else { "Sorceress" },
        "base_str": 20, "base_dex": 10, "base_int": 10, "start_node": 1, "ascendancies": []});
    let node = json!({"id": 1, "name": "Start", "kind": "normal", "ascendancy_name": null,
        "class_start_index": null, "group_id": null, "orbit": null, "orbit_index": null,
        "out_edges": [], "in_edges": [], "stats": [], "grant_passive_points": 0});
    let tree = json!({"game": game, "tree_version": version, "upstream_commit": "test",
        "classes": [class], "groups": [], "nodes": [node]});
    write_json(&dir.join(format!("tree-{game}-{version}.json")), &tree)?;
    let data = json!({"game": game, "upstream_commit": "test",
        "bases": [], "gems": [], "skills": []});
    write_json(&dir.join(format!("game-data-{game}.json")), &data)
}

/// Writes a corpus with one good build, one broken build, and one build without golden file.
fn write_corpus(corpus: &Path, data: &Path, game: Game) -> TestResult {
    write_corpus_at(&corpus.join(game.as_str()), data, game)
}

fn write_corpus_at(root: &Path, data: &Path, game: Game) -> TestResult {
    let xml = build_xml(game);
    let bundle = GameBundle::load_from_dir(game, data)?;
    let engine = evaluate_build(&import_build_input(&xml)?, &bundle)?;
    let life = engine.stat("Life").ok_or("engine has no Life")?;

    fs::create_dir_all(root.join("builds"))?;
    fs::write(root.join("builds/a_good.xml"), &xml)?;
    fs::write(root.join("builds/b_broken.xml"), "<PathOfBuilding>")?;
    fs::write(root.join("builds/c_no_golden.xml"), &xml)?;
    let snapshot = |id: &str| {
        json!({"build_id": id, "game": game, "upstream_commit": "test", "tree_version": null,
            "class_name": null, "ascendancy_name": null, "level": 20,
            "output": {"Life": life, "Mana": engine.stat("Mana").unwrap_or(0.0) + 5.0,
                       "NotCalculatedYet": 1.0}})
    };
    write_json(&root.join("golden/a_good.json"), &snapshot("a_good"))?;
    write_json(&root.join("golden/b_broken.json"), &snapshot("b_broken"))
}

/// A temporary corpus and data directory with the real builds of both games.
fn both_games_fixture(
    name: &str,
) -> Result<(TempDir, PathBuf, PathBuf), Box<dyn std::error::Error>> {
    let dir = TempDir::new(name)?;
    let (corpus, data) = (dir.0.join("corpus"), dir.0.join("data"));
    for game in [Game::Poe1, Game::Poe2] {
        write_data(&data, game)?;
        write_corpus(&corpus, &data, game)?;
    }
    Ok((dir, corpus, data))
}

fn options(corpus: &Path, data: &Path, games: &[Game]) -> VerifyOptions {
    VerifyOptions {
        corpus: corpus.to_path_buf(),
        data: data.to_path_buf(),
        games: games.to_vec(),
        include_synthetic: false,
        tolerance: ParityTolerance::default(),
    }
}

#[test]
fn verifies_both_games() -> TestResult {
    let (_dir, corpus, data) = both_games_fixture("both")?;
    let report = verify_corpus(&options(&corpus, &data, &[Game::Poe1, Game::Poe2]))?;

    assert_eq!(report.games.len(), 2);
    assert!(!report.is_clean());
    for game in &report.games {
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
        render_markdown(&verify_corpus(&options(
            &corpus,
            &data,
            &[Game::Poe1, Game::Poe2]
        ))?)
    );
    Ok(())
}

#[test]
fn reports_missing_game_data() -> TestResult {
    let dir = TempDir::new("missing")?;
    let err = verify_corpus(&options(&dir.0, &dir.0, &[Game::Poe2]));
    assert!(
        err.is_err_and(
            |message| message.contains("game-data-poe2") || message.contains("tree-poe2")
        )
    );
    Ok(())
}

#[test]
fn include_synthetic_adds_sections_for_generated_builds() -> TestResult {
    let (_dir, corpus, data) = both_games_fixture("synthetic")?;
    for game in [Game::Poe1, Game::Poe2] {
        // Keep only the good build, so the synthetic section has no failures.
        let synthetic = corpus.join("synthetic").join(game.as_str());
        write_corpus_at(&synthetic, &data, game)?;
        fs::remove_file(synthetic.join("builds/b_broken.xml"))?;
        fs::remove_file(synthetic.join("builds/c_no_golden.xml"))?;
    }
    let games = [Game::Poe1, Game::Poe2];

    let real_only = verify_corpus(&options(&corpus, &data, &games))?;
    assert_eq!(real_only.games.len(), 2);
    assert!(real_only.games.iter().all(|g| g.corpus == CorpusKind::Real));

    let mut with_synthetic = options(&corpus, &data, &games);
    with_synthetic.include_synthetic = true;
    let report = verify_corpus(&with_synthetic)?;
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
    assert!(report.games[2].is_clean());
    let markdown = render_markdown(&report);
    assert!(markdown.contains("| poe2-synthetic | 1 | 0 | 0 | 0 |"));
    assert!(markdown.contains("## poe1-synthetic"));
    Ok(())
}

#[test]
fn cli_include_synthetic_flag_scores_synthetic_builds() -> TestResult {
    let dir = TempDir::new("cli-synthetic")?;
    let (corpus, data) = (dir.0.join("corpus"), dir.0.join("data"));
    write_data(&data, Game::Poe1)?;
    write_corpus_at(&corpus.join("poe1"), &data, Game::Poe1)?;
    write_corpus_at(&corpus.join("synthetic/poe1"), &data, Game::Poe1)?;
    let (corpus_arg, data_arg) = (corpus.to_string_lossy(), data.to_string_lossy());
    let base = [
        "verify",
        "--corpus",
        &corpus_arg,
        "--data",
        &data_arg,
        "--game",
        "poe1",
    ];

    assert!(!cli::run(&args(&base))?.text.contains("poe1-synthetic"));
    let mut flagged = base.to_vec();
    flagged.insert(1, "--include-synthetic");
    assert!(
        cli::run(&args(&flagged))?
            .text
            .contains("## poe1-synthetic")
    );

    // A corpus without synthetic builds is an error, not a silent skip.
    fs::remove_dir_all(corpus.join("synthetic"))?;
    assert!(cli::run(&args(&flagged)).is_err());
    Ok(())
}

fn args(list: &[&str]) -> Vec<OsString> {
    list.iter().map(OsString::from).collect()
}

#[test]
fn cli_writes_reports_and_gates_on_failures() -> TestResult {
    let dir = TempDir::new("cli")?;
    let (corpus, data) = (dir.0.join("corpus"), dir.0.join("data"));
    write_data(&data, Game::Poe1)?;
    write_corpus(&corpus, &data, Game::Poe1)?;
    fs::remove_file(corpus.join("poe1/builds/b_broken.xml"))?;
    fs::remove_file(corpus.join("poe1/builds/c_no_golden.xml"))?;

    let (json_path, md_path) = (dir.0.join("report.json"), dir.0.join("report.md"));
    let (corpus_arg, data_arg) = (corpus.to_string_lossy(), data.to_string_lossy());
    let (json_arg, md_arg) = (json_path.to_string_lossy(), md_path.to_string_lossy());
    let base = [
        "verify",
        "--corpus",
        &corpus_arg,
        "--data",
        &data_arg,
        "--game",
        "poe1",
    ];

    let mut full = base.to_vec();
    full.extend(["--json", &json_arg, "--markdown", &md_arg]);
    let outcome = cli::run(&args(&full))?;
    assert!(outcome.success);
    assert_eq!(outcome.text, fs::read_to_string(&md_path)?);
    let report: Value = serde_json::from_str(&fs::read_to_string(&json_path)?)?;
    assert_eq!(report["games"][0]["evaluated_builds"], 1);

    let mut gated = base.to_vec();
    gated.extend(["--fail-under", "99"]);
    assert!(!cli::run(&args(&gated))?.success);
    let mut lenient = base.to_vec();
    lenient.extend(["--fail-under", "10"]);
    assert!(cli::run(&args(&lenient))?.success);
    Ok(())
}

#[test]
fn cli_rejects_bad_arguments() {
    assert!(cli::run(&args(&["verify", "--data", "x"])).is_err());
    assert!(cli::run(&args(&["verify", "--bogus", "x"])).is_err());
    assert!(
        cli::run(&args(&[
            "verify", "--game", "poe3", "--corpus", "a", "--data", "b"
        ]))
        .is_err()
    );
    for invalid in ["-1", "101", "NaN", "inf", "abc"] {
        assert!(
            cli::run(&args(&[
                "verify",
                "--corpus",
                "a",
                "--data",
                "b",
                "--fail-under",
                invalid,
            ]))
            .is_err(),
            "expected --fail-under {invalid} to be rejected"
        );
    }
    assert!(cli::run(&args(&["nope"])).is_err());
}
