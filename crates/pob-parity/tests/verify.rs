//! `verify` on small temporary corpora for both games.

use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};

use pob_app::{GameBundle, evaluate_build, import_build_input};
use pob_core::Game;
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
    let node = json!({"mastery_effect_ids": [], "id": 1, "name": "Start", "kind": "normal", "ascendancy_name": null,
        "class_start_index": null, "group_id": null, "orbit": null, "orbit_index": null,
        "out_edges": [], "in_edges": [], "stats": [], "grant_passive_points": 0});
    let tree = json!({"mastery_effects": {}, "game": game, "tree_version": version, "upstream_commit": "test",
        "classes": [class], "groups": [], "nodes": [node]});
    write_json(&dir.join(format!("tree-{game}-{version}.json")), &tree)?;
    let data = pob_fixtures::complete_game_data(json!({"game": game, "upstream_commit": "test",
        "timeless_index": {"size": 0, "size_notable": 0, "local_to_global": [], "nodes": [{"id": 1, "index": 0, "size": 0}]},
        "bases": [], "gems": [], "skills": []}));
    write_json(&dir.join(format!("game-data-{game}.json")), &data)?;
    pob_fixtures::write_data_files(game, dir)?;
    Ok(())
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

/// A temporary corpus and data directory with real and synthetic builds of both games.
fn both_games_fixture(
    name: &str,
) -> Result<(TempDir, PathBuf, PathBuf), Box<dyn std::error::Error>> {
    let dir = TempDir::new(name)?;
    let (corpus, data) = (dir.0.join("corpus"), dir.0.join("data"));
    for game in [Game::Poe1, Game::Poe2] {
        write_data(&data, game)?;
        write_corpus(&corpus, &data, game)?;
        // Keep only the good build, so the synthetic section has no failures.
        let synthetic = corpus.join("synthetic").join(game.as_str());
        write_corpus_at(&synthetic, &data, game)?;
        fs::remove_file(synthetic.join("builds/b_broken.xml"))?;
        fs::remove_file(synthetic.join("builds/c_no_golden.xml"))?;
        fs::remove_file(synthetic.join("golden/b_broken.json"))?;
    }
    Ok((dir, corpus, data))
}

fn options(corpus: &Path, data: &Path) -> VerifyOptions {
    VerifyOptions {
        corpus: corpus.to_path_buf(),
        data: data.to_path_buf(),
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
    let (corpus_arg, data_arg) = (corpus.to_string_lossy(), data.to_string_lossy());
    let base = ["verify", "--corpus", &corpus_arg, "--data", &data_arg];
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
        vec!["verify", "--game", "poe1"],
        vec!["bench", "--corpus", "a", "--data", "b"],
        vec!["self-check", "x"],
    ] {
        assert!(cli::run(&args(&list)).is_err());
    }
}
