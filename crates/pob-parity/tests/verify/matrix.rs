//! The effect matrix and its ledger.

use std::fs;
use std::path::{Path, PathBuf};

use pob_app::GameBundle;
use pob_core::Game;
use pob_parity::cli;
use pob_parity::matrix::{MatrixReport, list_gaps, verify_matrix, write_ledger};
use pob_parity::verify::{DiffOptions, diff_build};
use serde_json::{Value, json};

use crate::TestResult;
use crate::common::TempDir;
use crate::fixture::{both_games_fixture, case_id, matrix_dir, write_case_golden, write_json};

type Error = Box<dyn std::error::Error>;

struct Fixture {
    _dir: TempDir,
    corpus: PathBuf,
    data: PathBuf,
    ledger: PathBuf,
}

impl Fixture {
    fn new(name: &str) -> Result<Self, Error> {
        let (dir, corpus, data) = both_games_fixture(name)?;
        let ledger = dir.0.join("ledger");
        Ok(Self {
            _dir: dir,
            corpus,
            data,
            ledger,
        })
    }

    fn bundle(&self, game: Game) -> Result<GameBundle, Error> {
        Ok(GameBundle::load_from_dir(game, &self.data)?)
    }

    fn verify(&self, game: Game) -> Result<MatrixReport, Error> {
        Ok(verify_matrix(
            &self.corpus,
            &self.ledger,
            &self.bundle(game)?,
        )?)
    }

    fn write_entry(&self, game: Game, text: &str) -> TestResult {
        fs::write(self.ledger.join(game.as_str()).join("entries.txt"), text)?;
        Ok(())
    }
}

fn mods(report: &MatrixReport) -> Result<[usize; 3], Error> {
    let score = report
        .kinds
        .iter()
        .find(|score| score.kind == "mods")
        .ok_or("no mods score")?;
    Ok([score.passed, score.failed, score.uncompared])
}

#[test]
fn passes_when_every_case_matches() -> TestResult {
    let fixture = Fixture::new("matrix-pass")?;
    for game in [Game::Poe1, Game::Poe2] {
        let report = fixture.verify(game)?;
        assert!(report.is_clean(), "{report:?}");
        assert_eq!(mods(&report)?, [1, 0, 0]);
    }
    Ok(())
}

#[test]
fn fails_on_a_failing_case_outside_the_ledger() -> TestResult {
    let fixture = Fixture::new("matrix-new")?;
    let (game, id) = (Game::Poe1, case_id(Game::Poe1));
    write_case_golden(&fixture.corpus, game, &json!({"Str": 1.0}))?;
    let report = fixture.verify(game)?;
    assert!(!report.is_clean());
    assert_eq!(mods(&report)?, [0, 1, 0]);
    assert_eq!(report.ledger.new_failures, std::slice::from_ref(&id));
    fixture.write_entry(game, &id)?;
    assert!(fixture.verify(game)?.is_clean());
    Ok(())
}

#[test]
fn fails_on_a_ledger_entry_that_passes_or_is_unknown() -> TestResult {
    let fixture = Fixture::new("matrix-stale")?;
    let (game, id) = (Game::Poe2, case_id(Game::Poe2));
    fixture.write_entry(game, &format!("{id}\npoe2/mods/unknown\n"))?;
    let report = fixture.verify(game)?;
    assert!(!report.is_clean());
    assert_eq!(report.ledger.stale, [id, "poe2/mods/unknown".to_owned()]);
    Ok(())
}

#[test]
fn rejects_a_ledger_that_is_not_in_order() -> TestResult {
    let fixture = Fixture::new("matrix-order")?;
    for text in ["poe1/b\npoe1/a\n", "poe1/a\npoe1/a\n", "poe2/a\n"] {
        fixture.write_entry(Game::Poe1, text)?;
        assert!(fixture.verify(Game::Poe1).is_err(), "{text}");
    }
    Ok(())
}

#[test]
fn fails_on_a_base_build_that_does_not_match() -> TestResult {
    let fixture = Fixture::new("matrix-base")?;
    let path = matrix_dir(&fixture.corpus, Game::Poe1).join("base-golden/plain.json");
    let mut golden: Value = serde_json::from_str(&fs::read_to_string(&path)?)?;
    golden["output"]["Life"] = json!(1.0);
    write_json(&path, &golden)?;
    let report = fixture.verify(Game::Poe1)?;
    assert!(!report.is_clean());
    assert_eq!(report.base_failures, ["plain: Life"]);
    assert!(
        write_ledger(
            &fixture.corpus,
            &fixture.ledger,
            &fixture.bundle(Game::Poe1)?
        )
        .is_err()
    );
    Ok(())
}

#[test]
fn a_missing_nested_table_is_one_ledger_entry() -> TestResult {
    let fixture = Fixture::new("matrix-nested")?;
    let path = matrix_dir(&fixture.corpus, Game::Poe1).join("cases/mods.jsonl");
    fs::write(&path, fs::read_to_string(&path)?.replace("\"+10 to", "\""))?;
    write_case_golden(&fixture.corpus, Game::Poe1, &json!({"Minion.Life": 1.0}))?;
    let report = fixture.verify(Game::Poe1)?;
    assert_eq!(mods(&report)?, [0, 0, 1]);
    assert_eq!(report.ledger.new_failures, ["poe1/output/Minion"]);
    assert_eq!(report.missing_tables, ["poe1/output/Minion"]);
    Ok(())
}

#[test]
fn rejects_a_case_without_output_or_base() -> TestResult {
    let fixture = Fixture::new("matrix-invalid")?;
    let path = matrix_dir(&fixture.corpus, Game::Poe1).join("cases/mods.jsonl");
    let case = fs::read_to_string(&path)?;
    for text in [case.replace("plain", "other"), String::new()] {
        fs::write(&path, &text)?;
        assert!(fixture.verify(Game::Poe1).is_err(), "{text}");
    }
    Ok(())
}

fn ledger_text(ledger: &Path, file: &str) -> Result<String, Error> {
    Ok(fs::read_to_string(ledger.join(file))?)
}

#[test]
fn write_ledger_records_the_failing_cases_by_topic() -> TestResult {
    let fixture = Fixture::new("matrix-write")?;
    let game = Game::Poe1;
    fixture.write_entry(game, "poe1/mods/old\n")?;
    write_case_golden(&fixture.corpus, game, &json!({"Str": 1.0}))?;
    let [corpus, data, ledger] =
        [&fixture.corpus, &fixture.data, &fixture.ledger].map(|p| p.as_os_str().to_owned());
    let args = [
        "write-ledger".into(),
        "--corpus".into(),
        corpus,
        "--data".into(),
        data,
        "--ledger".into(),
        ledger,
    ];
    assert_eq!(cli::run(&args)?.text, "poe1: 1 entries\npoe2: 0 entries\n");
    let text = ledger_text(&fixture.ledger, "poe1/mods/attributes.txt")?;
    assert_eq!(text, format!("{}\n", case_id(game)));
    assert!(!fixture.ledger.join("poe1/entries.txt").exists());
    assert!(fixture.verify(game)?.is_clean());
    Ok(())
}

#[test]
fn write_ledger_keeps_the_reasons() -> TestResult {
    let fixture = Fixture::new("matrix-reason")?;
    let (game, id) = (Game::Poe1, case_id(Game::Poe1));
    write_case_golden(&fixture.corpus, game, &json!({"Str": 1.0}))?;
    let entry = format!("# upstream reads the wrong slot\n{id}\n");
    fixture.write_entry(game, &entry)?;
    let report = fixture.verify(game)?;
    assert!(report.is_clean());
    let ledger = &report.ledger;
    assert_eq!((ledger.with_reason, ledger.without_reason), (1, 0));
    let count = write_ledger(&fixture.corpus, &fixture.ledger, &fixture.bundle(game)?)?;
    assert_eq!(count, 1);
    let text = ledger_text(&fixture.ledger, "poe1/mods/attributes.txt")?;
    assert_eq!(text, entry);
    Ok(())
}

#[test]
fn fails_on_a_value_that_upstream_drops() -> TestResult {
    let fixture = Fixture::new("matrix-dropped")?;
    let (game, id) = (Game::Poe1, case_id(Game::Poe1));
    write_case_golden(&fixture.corpus, game, &json!({"Str": null}))?;
    let report = fixture.verify(game)?;
    assert_eq!(report.ledger.new_failures, std::slice::from_ref(&id));
    let diff = diff_build(&DiffOptions {
        corpus: fixture.corpus.clone(),
        data: fixture.data.clone(),
        build_id: id,
    })?;
    assert!(diff.contains("Str | 30 | - | mismatch"), "{diff}");
    Ok(())
}

#[test]
fn reports_the_causes_and_the_keys_of_failing_cases() -> TestResult {
    let fixture = Fixture::new("matrix-gaps")?;
    let (game, id) = (Game::Poe1, case_id(Game::Poe1));
    write_case_golden(&fixture.corpus, game, &json!({"Str": 1.0}))?;
    let text = list_gaps(&fixture.corpus, &fixture.bundle(game)?)?;
    assert!(text.contains("## Line not parsed: 0 groups"), "{text}");
    assert!(text.contains(&format!("    {id}\n")), "{text}");
    let diff = diff_build(&DiffOptions {
        corpus: fixture.corpus.clone(),
        data: fixture.data.clone(),
        build_id: id,
    })?;
    assert!(diff.contains("Modifiers: +10 to Strength"), "{diff}");
    assert!(diff.contains("Str | 30 | 1 | mismatch"), "{diff}");
    Ok(())
}
