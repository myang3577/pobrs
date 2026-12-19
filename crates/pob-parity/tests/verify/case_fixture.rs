//! A temporary corpus for the tests of the matrix and the variations.

use std::fs;
use std::path::PathBuf;

use pob_build::GameData;
use pob_core::Game;
use pob_parity::matrix::{MatrixReport, verify_matrix};
use pob_parity::verify::{DiffOptions, diff_build};

use crate::TestResult;
use crate::common::TempDir;
use crate::fixture::both_games_fixture;

pub(crate) type Error = Box<dyn std::error::Error>;

/// The corpus of [`both_games_fixture`] and an empty ledger.
pub(crate) struct CaseFixture {
    _dir: TempDir,
    pub(crate) corpus: PathBuf,
    pub(crate) data: PathBuf,
    pub(crate) ledger: PathBuf,
}

impl CaseFixture {
    pub(crate) fn new(name: &str) -> Result<Self, Error> {
        let (dir, corpus, data) = both_games_fixture(name)?;
        let ledger = dir.0.join("ledger");
        Ok(Self {
            _dir: dir,
            corpus,
            data,
            ledger,
        })
    }

    pub(crate) fn game_data(&self, game: Game) -> Result<GameData, Error> {
        Ok(GameData::load_from_dir(game, &self.data)?)
    }

    pub(crate) fn verify(&self, game: Game) -> Result<MatrixReport, Error> {
        Ok(verify_matrix(
            &self.corpus,
            &self.ledger,
            &self.game_data(game)?,
        )?)
    }

    pub(crate) fn write_entry(&self, game: Game, text: &str) -> TestResult {
        fs::write(self.ledger.join(game.as_str()).join("entries.txt"), text)?;
        Ok(())
    }

    /// Returns the text of `pob-parity diff` for a case.
    pub(crate) fn diff(&self, id: String) -> Result<String, Error> {
        Ok(diff_build(&DiffOptions {
            corpus: self.corpus.clone(),
            data: self.data.clone(),
            build_id: id,
        })?)
    }
}
