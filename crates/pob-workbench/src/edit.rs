//! Edit the active build, preview passive nodes, and export.
//!
//! Each edit returns the updated [`BuildView`].

use crate::WorkbenchError;

use pob_app::{AppError, AppState, GemPick};
use pob_core::Game;
use serde::Serialize;

use crate::{BuildView, Workbench};

#[cfg(test)]
mod build_tests;

/// Configuration values and edits.
pub mod config;
#[cfg(test)]
mod config_tests;
#[cfg(test)]
mod history_tests;

#[cfg(test)]
mod imbued_tests;
/// Item pool and display item views and edits.
pub mod items;
/// The text model of the Notes tab.
pub mod notes;
/// Party edits.
pub mod party;
pub(crate) mod passive;
#[cfg(test)]
mod passive_tests;
/// Build sets and loadouts.
pub mod sets;
pub(crate) mod skills;
#[cfg(test)]
mod skills_tests;
/// Passive node choices and previews.
pub mod tree_choices;
pub(crate) mod tree_specs;

pub use config::ConfigValue;

/// The active build in both export formats.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ExportedBuild {
    /// `PoB` build XML.
    pub xml: String,
    /// `PoB` share code of the XML.
    pub share_code: String,
}

impl Workbench {
    /// Applies an edit, then returns the view of the edited build.
    ///
    /// The edit stays when the calculation of the view fails, because the build is still valid.
    pub(crate) fn edit<T>(
        &self,
        edit: impl FnOnce(&mut AppState) -> Result<T, AppError>,
    ) -> Result<BuildView, WorkbenchError> {
        let mut state = self.lock()?;
        edit(&mut state)?;
        self.view_of(&state)?.ok_or(AppError::NoActiveBuild.into())
    }

    /// Starts a clean build for the selected game.
    ///
    /// # Errors
    ///
    /// Returns an error if the active build cannot apply the edit or calculate the result.
    pub fn new_build(&self, game: Game) -> Result<BuildView, WorkbenchError> {
        self.edit(|state| {
            state.new_build(game)?;
            self.remember_last_build(state);
            Ok(())
        })
    }

    /// Sets the character level, class, ascendancy, and bandit choice.
    ///
    /// # Errors
    ///
    /// Returns an error if the active build cannot apply the edit or calculate the result.
    pub fn set_build_header(
        &self,
        level: Option<u32>,
        class_name: &str,
        ascendancy_name: Option<&str>,
        bandit: Option<String>,
    ) -> Result<BuildView, WorkbenchError> {
        self.edit(|state| state.set_build_header(level, class_name, ascendancy_name, bandit))
    }

    /// Sets the active build's bandit and Pantheon choices.
    ///
    /// # Errors
    ///
    /// Returns an error if the active build cannot apply the edit or calculate the result.
    pub fn set_character_choices(
        &self,
        bandit: Option<&str>,
        pantheon_major: Option<&str>,
        pantheon_minor: Option<&str>,
    ) -> Result<BuildView, WorkbenchError> {
        self.edit(|state| state.set_character_choices(bandit, pantheon_major, pantheon_minor))
    }

    /// Selects the skill group used for the main calculation.
    ///
    /// # Errors
    ///
    /// Returns an error if the active build cannot apply the edit or calculate the result.
    pub fn set_main_socket_group(
        &self,
        main_socket_group: u32,
    ) -> Result<BuildView, WorkbenchError> {
        self.edit(|state| state.set_main_socket_group(main_socket_group))
    }

    /// Adds an item from its text and equips it in the specified slot.
    ///
    /// # Errors
    ///
    /// Returns an error if the active build cannot apply the edit or calculate the result.
    pub fn equip_custom_item(
        &self,
        slot: &str,
        raw_text: &str,
    ) -> Result<BuildView, WorkbenchError> {
        self.edit(|state| state.equip_custom_item(slot, raw_text))
    }

    /// Removes the equipped item from a slot.
    ///
    /// # Errors
    ///
    /// Returns an error if the active build cannot apply the edit or calculate the result.
    pub fn unequip_slot(&self, slot: &str) -> Result<BuildView, WorkbenchError> {
        self.edit(|state| state.unequip_slot(slot))
    }

    /// Changes whether the flask or charm in the slot is active.
    ///
    /// # Errors
    ///
    /// Returns an error if the active build cannot apply the edit or calculate the result.
    pub fn toggle_flask(&self, slot: &str) -> Result<BuildView, WorkbenchError> {
        self.edit(|state| state.toggle_flask(slot))
    }

    /// Adds a socket group with the supplied label and equipment slot.
    ///
    /// # Errors
    ///
    /// Returns an error if the active build cannot apply the edit or calculate the result.
    pub fn add_skill_group(
        &self,
        label: Option<String>,
        slot: Option<String>,
    ) -> Result<BuildView, WorkbenchError> {
        self.edit(|state| state.add_skill_group(label, slot))
    }

    /// Removes a socket group from the active skill set.
    ///
    /// # Errors
    ///
    /// Returns an error if the active build cannot apply the edit or calculate the result.
    pub fn remove_skill_group(&self, group_index: usize) -> Result<BuildView, WorkbenchError> {
        self.edit(|state| state.remove_skill_group(group_index))
    }

    /// Adds the selected gem to a socket group.
    ///
    /// # Errors
    ///
    /// Returns an error if the active build cannot apply the edit or calculate the result.
    pub fn add_gem(
        &self,
        group_index: usize,
        pick: &GemPick<'_>,
    ) -> Result<BuildView, WorkbenchError> {
        self.edit(|state| state.add_gem(group_index, pick))
    }

    /// Replaces a gem in a socket group with the selected gem.
    ///
    /// # Errors
    ///
    /// Returns an error if the active build cannot apply the edit or calculate the result.
    pub fn replace_gem(
        &self,
        group_index: usize,
        gem_index: usize,
        pick: &GemPick<'_>,
    ) -> Result<BuildView, WorkbenchError> {
        self.edit(|state| state.replace_gem(group_index, gem_index, pick))
    }

    /// Removes a gem from a socket group.
    ///
    /// # Errors
    ///
    /// Returns an error if the active build cannot apply the edit or calculate the result.
    pub fn remove_gem(
        &self,
        group_index: usize,
        gem_index: usize,
    ) -> Result<BuildView, WorkbenchError> {
        self.edit(|state| state.remove_gem(group_index, gem_index))
    }

    /// Sets whether a socket group contributes to Full DPS.
    ///
    /// # Errors
    ///
    /// Returns an error if the active build cannot apply the edit or calculate the result.
    pub fn set_skill_group_full_dps(
        &self,
        group_index: usize,
        include_in_full_dps: bool,
    ) -> Result<BuildView, WorkbenchError> {
        self.edit(|state| state.set_skill_group_full_dps(group_index, include_in_full_dps))
    }

    /// Sets or clears the imbued support of a skill gem.
    ///
    /// # Errors
    ///
    /// Returns an error if the active build cannot apply the edit or calculate the result.
    pub fn set_imbued_support(
        &self,
        group_index: usize,
        imbued_support: Option<String>,
    ) -> Result<BuildView, WorkbenchError> {
        self.edit(|state| state.set_imbued_support(group_index, imbued_support))
    }

    /// Changes whether a socket group is enabled.
    ///
    /// # Errors
    ///
    /// Returns an error if the active build cannot apply the edit or calculate the result.
    pub fn toggle_skill_group(&self, group_index: usize) -> Result<BuildView, WorkbenchError> {
        self.edit(|state| state.toggle_skill_group(group_index))
    }

    /// Changes whether a gem in a socket group is enabled.
    ///
    /// # Errors
    ///
    /// Returns an error if the active build cannot apply the edit or calculate the result.
    pub fn toggle_gem(
        &self,
        group_index: usize,
        gem_index: usize,
    ) -> Result<BuildView, WorkbenchError> {
        self.edit(|state| state.toggle_gem(group_index, gem_index))
    }

    /// Replaces the active build's notes.
    ///
    /// # Errors
    ///
    /// Returns an error if the active build cannot apply the edit or calculate the result.
    pub fn update_notes(&self, notes: String) -> Result<BuildView, WorkbenchError> {
        self.edit(|state| state.update_notes(notes))
    }

    /// Undoes the last build edit and returns the resulting view.
    ///
    /// # Errors
    ///
    /// Returns an error if the active build cannot apply the edit or calculate the result.
    pub fn undo_build(&self) -> Result<BuildView, WorkbenchError> {
        self.edit(AppState::undo)
    }

    /// Reapplies the last undone build edit and returns the resulting view.
    ///
    /// # Errors
    ///
    /// Returns an error if the active build cannot apply the edit or calculate the result.
    pub fn redo_build(&self) -> Result<BuildView, WorkbenchError> {
        self.edit(AppState::redo)
    }

    /// Exports the active build as XML and a share code.
    ///
    /// # Errors
    ///
    /// Returns an error if the requested data cannot be read or the operation fails.
    pub fn export_build(&self) -> Result<ExportedBuild, WorkbenchError> {
        let xml = self.lock()?.export_build_xml()?;
        let share_code = pob_core::codec::encode_share_code(&xml).map_err(AppError::ShareCode)?;
        Ok(ExportedBuild { xml, share_code })
    }
}
