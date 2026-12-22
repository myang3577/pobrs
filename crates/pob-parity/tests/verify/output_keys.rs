//! Client data entries for one output key in every comparison of a game.

use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};

use pob_core::Game;
use pob_parity::cli;
use pob_parity::verify::{VerifyReport, render_markdown, verify_corpus};

use crate::common::TempDir;
use crate::fixture::{both_games_fixture, case_id, change_every_golden, make_clean, variation_id};
use crate::{TestResult, options};

type Error = Box<dyn std::error::Error>;

const ENTRY: &str = "# Client data: GameConstants.TrapBaseLimit overrides upstream \
                     Modules/CalcSetup.lua:1000\npoe2/output/Life\n";

/// A clean corpus and a ledger.
struct Fixture {
    _dir: TempDir,
    corpus: PathBuf,
    data: PathBuf,
    ledger: PathBuf,
}

impl Fixture {
    fn new(name: &str) -> Result<Self, Error> {
        let (dir, corpus, data) = both_games_fixture(name)?;
        make_clean(&corpus)?;
        let ledger = dir.0.join("ledger");
        fs::write(ledger.join("poe2/output.txt"), ENTRY)?;
        Ok(Self {
            _dir: dir,
            corpus,
            data,
            ledger,
        })
    }

    fn verify(&self) -> Result<VerifyReport, Error> {
        Ok(verify_corpus(&options(&self.corpus, &self.data))?)
    }

    fn write_ledger(&self) -> Result<String, Error> {
        let path = |path: &Path| path.as_os_str().to_owned();
        let args: [OsString; 7] = [
            "write-ledger".into(),
            "--corpus".into(),
            path(&self.corpus),
            "--data".into(),
            path(&self.data),
            "--ledger".into(),
            path(&self.ledger),
        ];
        Ok(cli::run(&args)?.text)
    }
}

#[test]
fn an_output_key_entry_excuses_the_key_in_every_comparison_of_its_game() -> TestResult {
    let fixture = Fixture::new("output-key-everywhere")?;
    change_every_golden(&fixture.corpus, Game::Poe2, "Life", 1.0)?;
    let report = fixture.verify()?;
    assert!(report.is_clean(), "{report:?}");
    // A real build, a synthetic build, a base build, a matrix case, and a variation.
    assert_eq!(report.output_keys.comparisons["poe2/output/Life"], 5);
    assert_eq!(report.output_keys.ledger.ledgered, ["poe2/output/Life"]);
    for section in [&report.games[1], &report.games[3]] {
        assert_eq!(section.passed_builds(), 1);
        assert_eq!(section.builds[0].client_data_keys, 1);
        assert_eq!(section.mismatched_keys, 0);
    }
    let markdown = render_markdown(&report);
    assert!(
        markdown.contains("- `poe2/output/Life`: 5 comparisons differ"),
        "{markdown}"
    );

    // The key of the other game is not excused.
    change_every_golden(&fixture.corpus, Game::Poe1, "Life", 1.0)?;
    let report = fixture.verify()?;
    assert_eq!(report.games[0].ledger.new_failures, ["poe1/builds/a_good"]);
    assert_eq!(report.matrix[0].base_failures, ["plain: Life"]);
    assert!(report.matrix[1].is_clean(), "{report:?}");
    Ok(())
}

#[test]
fn other_keys_of_the_comparisons_still_fail() -> TestResult {
    let fixture = Fixture::new("output-key-others")?;
    change_every_golden(&fixture.corpus, Game::Poe2, "Life", 1.0)?;
    change_every_golden(&fixture.corpus, Game::Poe2, "Mana", 1.0)?;
    let report = fixture.verify()?;
    assert!(!report.is_clean());
    assert_eq!(report.games[1].ledger.new_failures, ["poe2/builds/a_good"]);
    assert_eq!(report.games[1].mismatched_keys, 1);
    assert_eq!(report.games[1].top_mismatches[0].key, "Mana");
    assert_eq!(
        report.games[3].ledger.new_failures,
        ["poe2/builds/synthetic/a_good"]
    );
    assert_eq!(report.matrix[1].base_failures, ["plain: Mana"]);
    assert_eq!(
        report.matrix[1].ledger.new_failures,
        [case_id(Game::Poe2), variation_id(Game::Poe2)]
    );
    assert!(report.output_keys.ledger.is_clean(), "{report:?}");
    Ok(())
}

#[test]
fn an_output_key_entry_is_stale_when_no_comparison_differs() -> TestResult {
    let fixture = Fixture::new("output-key-stale")?;
    let report = fixture.verify()?;
    assert!(!report.is_clean());
    assert_eq!(report.output_keys.ledger.stale, ["poe2/output/Life"]);
    let markdown = render_markdown(&report);
    assert!(
        markdown.contains("`poe2/output/Life`: no listed key differs: Life"),
        "{markdown}"
    );
    Ok(())
}

#[test]
fn write_ledger_keeps_an_output_key_only_while_a_comparison_differs() -> TestResult {
    let fixture = Fixture::new("output-key-write")?;
    let path = fixture.ledger.join("poe2/output.txt");
    change_every_golden(&fixture.corpus, Game::Poe2, "Life", 1.0)?;
    assert_eq!(
        fixture.write_ledger()?,
        "poe1: 0 entries\npoe2: 1 entries\n"
    );
    assert_eq!(fs::read_to_string(&path)?, ENTRY);

    let clean = Fixture::new("output-key-write-stale")?;
    assert_eq!(clean.write_ledger()?, "poe1: 0 entries\npoe2: 0 entries\n");
    assert!(!clean.ledger.join("poe2/output.txt").exists());
    Ok(())
}
