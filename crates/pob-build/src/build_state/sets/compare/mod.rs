//! Builds that the Compare tab compares with the active build, as upstream `CompareTab.lua` and
//! `CompareEntry.lua` keep them.
//!
//! Each compared build is a full session of its own with the game data of the active build, so
//! its sets, main skill, Calcs choices, and config change with the same edits as the active
//! build. A replacement of the active build removes the compared builds, as upstream makes a new
//! Compare tab for each build.
//!
//! One compared build can be the pinned build: the active build as it was at an earlier time. Its
//! owner gives the document of that time.

mod copy;
mod equip_preview;
mod power;
mod power_config;
mod power_gems;
mod power_rows;

use std::sync::Arc;

use pob_core::build_xml::BuildDocument;

use crate::{BuildError, BuildInput, BuildState, BuildSummary, GameData};

pub use copy::ComparedItemPlace;
pub use power::{ComparePowerCategories, ComparePowerSnapshot};
pub use power_rows::{ComparePowerCategory, ComparePowerReport, ComparePowerRow};

/// The name of the pinned build.
const PINNED_LABEL: &str = "Before your changes";

/// A compared build and its name in the "Compare with" list.
#[derive(Debug)]
struct CompareEntry {
    id: u64,
    label: String,
    state: BuildState,
    /// The document of the pinned build. `None` for a build that the user added.
    pin: Option<Arc<BuildDocument>>,
}

/// The compared builds and the one that the Compare tab shows.
#[derive(Debug)]
pub(in crate::build_state) struct ComparedBuilds {
    entries: Vec<CompareEntry>,
    /// Position of the shown build in `entries`. It is 0 when there is no build.
    active: usize,
    /// The ID of the next entry.
    next_id: u64,
}

impl ComparedBuilds {
    pub(in crate::build_state) const fn new() -> Self {
        Self {
            entries: Vec::new(),
            active: 0,
            next_id: 0,
        }
    }

    const fn take_id(&mut self) -> u64 {
        let id = self.next_id;
        self.next_id += 1;
        id
    }
}

/// A compared build in the "Compare with" list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ComparedBuildRow {
    /// Identifies the build among the compared builds of the active build, also after a removal of
    /// another one. A new pinned build keeps the ID of the one before it.
    pub id: u64,
    /// Name of the build.
    pub label: String,
    /// Whether this is the pinned build and not a build that the user added.
    pub is_pinned: bool,
    /// Class, ascendancy, and level of the build.
    pub summary: BuildSummary,
}

/// The compared builds and the one that the Compare tab shows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ComparedBuildList {
    /// The builds in the order in which they came.
    pub rows: Vec<ComparedBuildRow>,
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
            let added = self
                .open
                .compared
                .entries
                .iter()
                .filter(|entry| entry.pin.is_none());
            format!("Build {}", added.count() + 1)
        } else {
            label.to_owned()
        };
        let id = self.open.compared.take_id();
        self.open.compared.entries.push(CompareEntry {
            id,
            label,
            state,
            pin: None,
        });
        self.open.compared.active = self.open.compared.entries.len() - 1;
        Ok(())
    }

    /// Shows the pinned build `pin`. The same `pin` keeps the edits of its session, and another
    /// one replaces the pinned build before it.
    ///
    /// # Errors
    ///
    /// See [`Self::add_compared_build`].
    pub fn show_pinned_build(&mut self, pin: &Arc<BuildDocument>) -> Result<(), BuildError> {
        let place = self
            .open
            .compared
            .entries
            .iter()
            .position(|entry| entry.pin.is_some());
        let is_current = place
            .and_then(|place| self.open.compared.entries[place].pin.as_ref())
            .is_some_and(|shown| Arc::ptr_eq(shown, pin));
        let place = place.unwrap_or(self.open.compared.entries.len());
        if !is_current {
            let game_data = self.comparison_data(pin)?;
            let state = Self::compared_session(BuildDocument::clone(pin), game_data)?;
            let compared = &mut self.open.compared;
            let id = match compared.entries.get(place) {
                Some(shown) => shown.id,
                None => compared.take_id(),
            };
            let entry = CompareEntry {
                id,
                label: PINNED_LABEL.to_owned(),
                state,
                pin: Some(Arc::clone(pin)),
            };
            match compared.entries.get_mut(place) {
                Some(shown) => *shown = entry,
                None => compared.entries.push(entry),
            }
        }
        self.open.compared.active = place;
        Ok(())
    }

    /// Shows the pinned build `pin` unless a build that the user added shows.
    ///
    /// # Errors
    ///
    /// See [`Self::add_compared_build`].
    pub fn follow_pinned_build(&mut self, pin: &Arc<BuildDocument>) -> Result<(), BuildError> {
        let shown = self.open.compared.entries.get(self.open.compared.active);
        if shown.is_some_and(|entry| entry.pin.is_none()) {
            return Ok(());
        }
        self.show_pinned_build(pin)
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

    /// The compared builds and the shown build.
    ///
    /// # Errors
    ///
    /// Returns [`BuildError::NoActiveBuild`] if the session of a compared build has no build.
    pub fn compared_build_list(&self) -> Result<ComparedBuildList, BuildError> {
        let rows = self
            .open
            .compared
            .entries
            .iter()
            .map(|entry| {
                let doc = entry.state.active_build_ref()?;
                Ok(ComparedBuildRow {
                    id: entry.id,
                    label: entry.label.clone(),
                    is_pinned: entry.pin.is_some(),
                    summary: BuildSummary::from_document(doc),
                })
            })
            .collect::<Result<Vec<_>, BuildError>>()?;
        let active = (!rows.is_empty()).then_some(self.open.compared.active);
        Ok(ComparedBuildList { rows, active })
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
