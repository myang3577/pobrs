//! Game data loading and diagnostics at startup.

use std::path::{Path, PathBuf};

use pob_app::GameBundle;
use pob_core::Game;

use crate::{Workbench, WorkbenchError};

/// A game whose data did not load at startup.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RestoreError {
    /// Game whose data did not load.
    pub game: Game,
    /// The data directory, if the app could resolve it.
    pub dir: Option<String>,
    /// Why the data did not load.
    pub message: String,
}

impl Workbench {
    /// Loads both games from the app's resolved startup directory and records load errors.
    pub fn load_startup_data(&self, data_dir: &Result<PathBuf, WorkbenchError>) {
        let errors = [Game::Poe1, Game::Poe2]
            .into_iter()
            .filter_map(|game| match data_dir {
                Ok(dir) => {
                    self.load_bundle_into_session(game, dir)
                        .err()
                        .map(|error| RestoreError {
                            game,
                            dir: Some(dir.display().to_string()),
                            message: error.to_string(),
                        })
                }
                Err(error) => Some(RestoreError {
                    game,
                    dir: None,
                    message: error.to_string(),
                }),
            })
            .collect();
        self.settings.set_restore_errors(errors);
    }

    fn load_bundle_into_session(&self, game: Game, dir: &Path) -> Result<(), WorkbenchError> {
        // Load before locking because reading the data files is slow.
        let bundle = GameBundle::load_from_dir(game, dir)?;
        {
            let mut state = self.lock()?;
            state.load_bundle(bundle);
            state.refresh_blank_build(game);
        }
        self.assets.set_data_dir(game, dir);
        Ok(())
    }
}
