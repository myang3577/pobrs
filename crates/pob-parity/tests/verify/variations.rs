//! The variations: real builds with edits, in the same ledger as the effect matrix.

use std::fs;
use std::path::PathBuf;

use pob_core::Game;
use pob_parity::matrix::{MatrixReport, write_ledger};
use serde_json::json;

use crate::TestResult;
use crate::case_fixture::{CaseFixture as Fixture, Error};
use crate::fixture::{variation_id, variations_dir, write_variation_golden};

fn cases_path(fixture: &Fixture, game: Game) -> PathBuf {
    variations_dir(&fixture.corpus, game).join("cases/items.jsonl")
}

fn items(report: &MatrixReport) -> Result<[usize; 3], Error> {
    let score = report
        .kinds
        .iter()
        .find(|score| score.kind == "variations/items")
        .ok_or("no variations/items score")?;
    Ok([score.passed, score.failed, score.uncompared])
}

#[test]
fn a_variation_is_a_case_of_its_kind() -> TestResult {
    let fixture = Fixture::new("variations-pass")?;
    for game in [Game::Poe1, Game::Poe2] {
        let report = fixture.verify(game)?;
        assert!(report.is_clean(), "{report:?}");
        assert_eq!(items(&report)?, [1, 0, 0]);
    }
    Ok(())
}

#[test]
fn a_failing_variation_goes_in_the_ledger_file_of_its_kind() -> TestResult {
    let fixture = Fixture::new("variations-fail")?;
    let (game, id) = (Game::Poe1, variation_id(Game::Poe1));
    write_variation_golden(&fixture.corpus, game, &json!({"Str": 1.0}))?;
    let report = fixture.verify(game)?;
    assert_eq!(items(&report)?, [0, 1, 0]);
    assert_eq!(report.ledger.new_failures, std::slice::from_ref(&id));
    let count = write_ledger(&fixture.corpus, &fixture.ledger, &fixture.game_data(game)?)?;
    assert_eq!(count, 1);
    let text = fs::read_to_string(fixture.ledger.join("poe1/variations/items.txt"))?;
    assert_eq!(text, format!("{id}\n"));
    assert!(fixture.verify(game)?.is_clean());
    let diff = fixture.diff(id)?;
    assert!(
        diff.contains("base: a_good\nedit 1:\n</Tree>\nby:\n</Tree><Config"),
        "{diff}"
    );
    assert!(diff.contains("Str | 30 | 1 | mismatch"), "{diff}");
    Ok(())
}

#[test]
fn an_edit_without_its_text_in_the_base_fails_the_case() -> TestResult {
    let fixture = Fixture::new("variations-edit")?;
    let path = cases_path(&fixture, Game::Poe2);
    fs::write(
        &path,
        fs::read_to_string(&path)?.replace("</Tree>", "</Items>"),
    )?;
    let report = fixture.verify(Game::Poe2)?;
    assert_eq!(items(&report)?, [0, 1, 0]);
    let diff = fixture.diff(variation_id(Game::Poe2))?;
    assert!(
        diff.contains("the text of edit 1 does not occur once"),
        "{diff}"
    );
    Ok(())
}

#[test]
fn rejects_a_variation_without_base_or_with_the_id_of_another_kind() -> TestResult {
    let fixture = Fixture::new("variations-invalid")?;
    let path = cases_path(&fixture, Game::Poe1);
    let case = fs::read_to_string(&path)?;
    let texts = [
        case.replace("\"base\":\"a_good\"", "\"base\":\"other\""),
        case.replace("variations/items/", "variations/skills/"),
    ];
    for text in texts {
        fs::write(&path, &text)?;
        assert!(fixture.verify(Game::Poe1).is_err(), "{text}");
    }
    Ok(())
}
