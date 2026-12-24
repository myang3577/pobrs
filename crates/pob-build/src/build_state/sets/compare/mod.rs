//! Builds that the Compare tab compares with the active build, as upstream `CompareTab.lua` and
//! `CompareEntry.lua` keep them.
//!
//! Each compared build is a full session of its own with the game data of the active build, so
//! its sets, main skill, Calcs choices, and config change with the same edits as the active
//! build. A replacement of the active build removes the compared builds, as upstream makes a new
//! Compare tab for each build.

mod copy;
mod equip_preview;
mod power;
mod power_config;
mod power_gems;
mod power_rows;

use std::sync::Arc;

use pob_core::build_xml::BuildDocument;

use crate::{BuildError, BuildInput, BuildState, GameData};

pub use copy::ComparedItemPlace;
pub use power::{ComparePowerCategories, ComparePowerSnapshot};
pub use power_rows::{ComparePowerCategory, ComparePowerReport, ComparePowerRow};

/// A compared build and its name in the "Compare with" list.
#[derive(Debug)]
struct CompareEntry {
    label: String,
    state: BuildState,
}

/// The compared builds and the one that the Compare tab shows.
#[derive(Debug)]
pub(in crate::build_state) struct ComparedBuilds {
    entries: Vec<CompareEntry>,
    /// Position of the shown build in `entries`. It is 0 when there is no build.
    active: usize,
}

impl ComparedBuilds {
    pub(in crate::build_state) const fn new() -> Self {
        Self {
            entries: Vec::new(),
            active: 0,
        }
    }
}

/// The names of the compared builds and the one that the Compare tab shows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ComparedBuildList {
    /// Names in the order of the "Compare with" list.
    pub labels: Vec<String>,
    /// 0-based position of the shown build. `None` when there is no compared build.
    pub active: Option<usize>,
}

impl BuildState {
    /// A session with the build `doc` and the game data `game_data`, for a compared build.
    ///
    /// # Errors
    ///
    /// Returns an error if the import of `doc` fails.
    pub fn compared_session(
        doc: BuildDocument,
        game_data: Arc<GameData>,
    ) -> Result<Self, BuildError> {
        let mut state = Self::new();
        match game_data.game {
            pob_core::Game::Poe1 => state.poe1_data = Some(game_data),
            pob_core::Game::Poe2 => state.poe2_data = Some(game_data),
        }
        state.import_document(BuildInput {
            doc,
            warnings: Vec::new(),
        })?;
        Ok(state)
    }

    /// Adds build XML or a build code as a compared build named `label` and shows it, as
    /// upstream `CompareTab:ImportBuild` does.
    ///
    /// # Errors
    ///
    /// Returns an error if no build is active, the input is not a build, the build belongs to
    /// another game than the active build, or the game data is not loaded.
    pub fn add_compared_build(&mut self, input: &str, label: &str) -> Result<(), BuildError> {
        let doc = self.read_build_input(input)?.doc;
        self.add_compared_document(doc, label)
    }

    /// Adds a parsed build like [`Self::add_compared_build`].
    ///
    /// # Errors
    ///
    /// See [`Self::add_compared_build`].
    pub fn add_compared_document(
        &mut self,
        doc: BuildDocument,
        label: &str,
    ) -> Result<(), BuildError> {
        let game_data = self.comparison_data(&doc)?;
        let state = Self::compared_session(doc, game_data)?;
        let label = label.trim();
        let label = if label.is_empty() {
            format!("Build {}", self.open.compared.entries.len() + 1)
        } else {
            label.to_owned()
        };
        self.open
            .compared
            .entries
            .push(CompareEntry { label, state });
        self.open.compared.active = self.open.compared.entries.len() - 1;
        Ok(())
    }

    /// The game data of the active build, for [`Self::compared_session`] of `doc`.
    ///
    /// # Errors
    ///
    /// Returns an error if no build is active, `doc` belongs to another game than the active
    /// build, or the game data is not loaded.
    pub fn comparison_data(&self, doc: &BuildDocument) -> Result<Arc<GameData>, BuildError> {
        let game = self.active_build_ref()?.game;
        if doc.game != game {
            return Err(BuildError::InvalidInput(format!(
                "cannot compare a {} build with a {} build",
                doc.game.display_name(),
                game.display_name()
            )));
        }
        self.game_data_shared(game)
            .ok_or(BuildError::GameDataNotLoaded(game))
    }

    /// Removes the compared build at the 0-based `index`. The shown build stays when it is
    /// another one, else the build before it shows.
    ///
    /// # Errors
    ///
    /// Returns [`BuildError::NotFound`] if there is no compared build at `index`.
    pub fn remove_compared_build(&mut self, index: usize) -> Result<(), BuildError> {
        self.compared_build(index)?;
        let compared = &mut self.open.compared;
        compared.entries.remove(index);
        if compared.active > index || compared.active >= compared.entries.len() {
            compared.active = compared.active.saturating_sub(1);
        }
        Ok(())
    }

    /// Shows the compared build at the 0-based `index`.
    ///
    /// # Errors
    ///
    /// Returns [`BuildError::NotFound`] if there is no compared build at `index`.
    pub fn select_compared_build(&mut self, index: usize) -> Result<(), BuildError> {
        self.compared_build(index)?;
        self.open.compared.active = index;
        Ok(())
    }

    /// The names of the compared builds and the shown build.
    #[must_use]
    pub fn compared_build_list(&self) -> ComparedBuildList {
        let labels: Vec<String> = self
            .open
            .compared
            .entries
            .iter()
            .map(|entry| entry.label.clone())
            .collect();
        let active = (!labels.is_empty()).then_some(self.open.compared.active);
        ComparedBuildList { labels, active }
    }

    /// The session of the compared build at the 0-based `index`.
    ///
    /// # Errors
    ///
    /// Returns [`BuildError::NotFound`] if there is no compared build at `index`.
    pub fn compared_build(&self, index: usize) -> Result<&Self, BuildError> {
        self.open
            .compared
            .entries
            .get(index)
            .map(|entry| &entry.state)
            .ok_or_else(|| BuildError::NotFound(format!("compared build {index}")))
    }

    /// The session of the compared build at the 0-based `index`, for an edit of its sets, main
    /// skill, Calcs choices, or config.
    ///
    /// # Errors
    ///
    /// Returns [`BuildError::NotFound`] if there is no compared build at `index`.
    pub fn compared_build_mut(&mut self, index: usize) -> Result<&mut Self, BuildError> {
        self.open
            .compared
            .entries
            .get_mut(index)
            .map(|entry| &mut entry.state)
            .ok_or_else(|| BuildError::NotFound(format!("compared build {index}")))
    }
}

#[cfg(test)]
mod calcs_tests;
#[cfg(test)]
mod copy_tests;
#[cfg(test)]
mod power_config_tests;
#[cfg(test)]
mod power_tests;
#[cfg(test)]
mod tests;
