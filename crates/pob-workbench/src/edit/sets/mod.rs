//! Switch and manage tree specs, item sets, skill sets, and config sets, and
//! the commands of the compared builds of the Compare tab.

/// Comparison build edits and views.
pub mod compare;

use crate::WorkbenchError;

use pob_build::{LoadoutEdit, LoadoutSelection, SetKind};

use crate::views::set_views::resolved;
use crate::{BuildView, Workbench};

impl Workbench {
    /// Selects the active passive tree spec by its one-based index.
    ///
    /// # Errors
    ///
    /// Returns an error if the active build cannot apply the edit or calculate the result.
    pub fn set_active_spec(&self, spec_index: u32) -> Result<BuildView, WorkbenchError> {
        self.edit(|state| state.set_active_spec(spec_index))
    }

    /// Selects the active item set by ID.
    ///
    /// # Errors
    ///
    /// Returns an error if the active build cannot apply the edit or calculate the result.
    pub fn set_active_item_set(&self, set_id: u32) -> Result<BuildView, WorkbenchError> {
        self.edit(|state| state.set_active_item_set(set_id))
    }

    /// Selects the active weapon set.
    ///
    /// # Errors
    ///
    /// Returns an error if the active build cannot apply the edit or calculate the result.
    pub fn set_weapon_set(&self, weapon_set: u32) -> Result<BuildView, WorkbenchError> {
        self.edit(|state| state.set_weapon_set(weapon_set))
    }

    /// Selects the active skill set by ID.
    ///
    /// # Errors
    ///
    /// Returns an error if the active build cannot apply the edit or calculate the result.
    pub fn set_active_skill_set(&self, set_id: u32) -> Result<BuildView, WorkbenchError> {
        self.edit(|state| state.set_active_skill_set(set_id))
    }

    /// Selects the active configuration set by ID.
    ///
    /// # Errors
    ///
    /// Returns an error if the active build cannot apply the edit or calculate the result.
    pub fn set_active_config_set(&self, set_id: u32) -> Result<BuildView, WorkbenchError> {
        self.edit(|state| state.set_active_config_set(set_id))
    }

    /// The ID of the active configuration set, as the build view shows it, without a
    /// calculation. `None` without an active build.
    ///
    /// # Errors
    ///
    /// Returns an error if the session is unavailable.
    pub fn active_config_set(&self) -> Result<Option<u32>, WorkbenchError> {
        Ok(self
            .lock()?
            .active_build()
            .map(|doc| resolved(&doc.config_sets, doc.active_config_set, |set| set.id)))
    }

    /// Selects the sets of a loadout in one undoable edit.
    ///
    /// # Errors
    ///
    /// Returns an error if the active build cannot apply the edit or calculate the result.
    pub fn switch_loadout(&self, selection: LoadoutSelection) -> Result<BuildView, WorkbenchError> {
        self.edit(|state| state.switch_loadout(selection))
    }

    /// Creates, renames, copies, customizes, deletes, or reorders a loadout in one undoable edit.
    ///
    /// # Errors
    ///
    /// Returns an error if the active build cannot apply the edit or calculate the result.
    pub fn edit_loadout(&self, edit: LoadoutEdit) -> Result<BuildView, WorkbenchError> {
        self.edit(|state| state.edit_loadout(edit))
    }

    /// Creates a set of the selected kind.
    ///
    /// # Errors
    ///
    /// Returns an error if the active build cannot apply the edit or calculate the result.
    pub fn create_set(
        &self,
        kind: SetKind,
        title: Option<String>,
        activate: bool,
    ) -> Result<BuildView, WorkbenchError> {
        self.edit(|state| state.create_set(kind, title, activate))
    }

    /// Copies an existing set into a new set.
    ///
    /// # Errors
    ///
    /// Returns an error if the active build cannot apply the edit or calculate the result.
    pub fn duplicate_set(
        &self,
        kind: SetKind,
        set_id: u32,
        title: Option<String>,
        activate: bool,
    ) -> Result<BuildView, WorkbenchError> {
        self.edit(|state| state.duplicate_set(kind, set_id, title, activate))
    }

    /// Changes the title of a set.
    ///
    /// # Errors
    ///
    /// Returns an error if the active build cannot apply the edit or calculate the result.
    pub fn rename_set(
        &self,
        kind: SetKind,
        set_id: u32,
        title: String,
    ) -> Result<BuildView, WorkbenchError> {
        self.edit(|state| state.rename_set(kind, set_id, title))
    }

    /// Moves a set to another position.
    ///
    /// # Errors
    ///
    /// Returns an error if the active build cannot apply the edit or calculate the result.
    pub fn move_set(&self, kind: SetKind, from: u32, to: u32) -> Result<BuildView, WorkbenchError> {
        self.edit(|state| state.move_set(kind, from, to))
    }

    /// Removes a set from the build.
    ///
    /// # Errors
    ///
    /// Returns an error if the active build cannot apply the edit or calculate the result.
    pub fn delete_set(&self, kind: SetKind, set_id: u32) -> Result<BuildView, WorkbenchError> {
        self.edit(|state| state.delete_set(kind, set_id))
    }

    /// Converts a tree spec to the selected tree version.
    ///
    /// # Errors
    ///
    /// Returns an error if the active build cannot apply the edit or calculate the result.
    pub fn convert_tree_spec(
        &self,
        version: &str,
        keep_original: bool,
    ) -> Result<BuildView, WorkbenchError> {
        self.edit(|state| state.convert_tree_spec(version, keep_original))
    }

    /// Converts all tree specs to the selected tree version.
    ///
    /// # Errors
    ///
    /// Returns an error if the active build cannot apply the edit or calculate the result.
    pub fn convert_all_tree_specs(&self, version: &str) -> Result<BuildView, WorkbenchError> {
        self.edit(|state| state.convert_all_tree_specs(version))
    }
}

#[cfg(test)]
mod tests;
