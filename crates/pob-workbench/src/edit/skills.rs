//! Update gem and skill group calculation controls, that reorder, paste,
//! and delete all skill groups, that set the Gem Options, and that preview the stat changes of a
//! skill group or gem edit.

use crate::WorkbenchError;
use pob_build::{
    GemUpdate, MonsterLibrary, PreviewStatDelta, SkillChoicesUpdate, SkillEditPreview,
    SkillGroupPaste, SkillGroupUpdate,
};

use pob_core::build_xml::GemOptions;

use crate::{BuildView, Workbench};

impl Workbench {
    /// Updates the calculation settings of a gem in a socket group.
    ///
    /// # Errors
    ///
    /// Returns an error if the active build cannot apply the edit or calculate the result.
    pub fn update_gem(
        &self,
        group_index: usize,
        gem_index: usize,
        patch: GemUpdate,
    ) -> Result<BuildView, WorkbenchError> {
        self.edit(|state| state.update_gem(group_index, gem_index, patch))
    }

    /// Updates the skill settings used for the main calculation.
    ///
    /// # Errors
    ///
    /// Returns an error if the active build cannot apply the edit or calculate the result.
    pub fn update_main_skill_choices(
        &self,
        choices: &SkillChoicesUpdate,
    ) -> Result<BuildView, WorkbenchError> {
        self.edit(|state| state.update_main_skill_choices(choices))
    }

    /// Updates the skill settings used in the Calcs view.
    ///
    /// # Errors
    ///
    /// Returns an error if the active build cannot apply the edit or calculate the result.
    pub fn update_calcs_skill_choices(
        &self,
        group_index: usize,
        active_skill: Option<u32>,
        choices: &SkillChoicesUpdate,
    ) -> Result<BuildView, WorkbenchError> {
        self.edit(|state| state.update_calcs_skill_choices(group_index, active_skill, choices))
    }

    /// Sets the selected monsters in a monster library for the active build.
    ///
    /// # Errors
    ///
    /// Returns an error if the active build cannot apply the edit or calculate the result.
    pub fn set_monster_library(
        &self,
        library: MonsterLibrary,
        ids: Vec<String>,
    ) -> Result<BuildView, WorkbenchError> {
        self.edit(|state| state.set_monster_library(library, ids))
    }

    /// Applies a patch to a socket group.
    ///
    /// # Errors
    ///
    /// Returns an error if the active build cannot apply the edit or calculate the result.
    pub fn update_skill_group(
        &self,
        group_index: usize,
        patch: SkillGroupUpdate,
    ) -> Result<BuildView, WorkbenchError> {
        self.edit(|state| state.update_skill_group(group_index, patch))
    }

    /// Moves a socket group to another position in the skill set.
    ///
    /// # Errors
    ///
    /// Returns an error if the active build cannot apply the edit or calculate the result.
    pub fn move_skill_group(
        &self,
        from_index: usize,
        to_index: usize,
    ) -> Result<BuildView, WorkbenchError> {
        self.edit(|state| state.move_skill_group(from_index, to_index))
    }

    /// Adds a socket group from copied skill data.
    ///
    /// # Errors
    ///
    /// Returns an error if the active build cannot apply the edit or calculate the result.
    pub fn paste_skill_group(&self, paste: SkillGroupPaste) -> Result<BuildView, WorkbenchError> {
        self.edit(|state| state.paste_skill_group(paste))
    }

    /// Removes the socket groups in the active skill set.
    ///
    /// # Errors
    ///
    /// Returns an error if the active build cannot apply the edit or calculate the result.
    pub fn remove_all_skill_groups(&self) -> Result<BuildView, WorkbenchError> {
        self.edit(pob_build::BuildState::remove_all_skill_groups)
    }

    /// Optimizes the sockets of a skill group.
    ///
    /// # Errors
    ///
    /// Returns an error if the active build cannot apply the edit or calculate the result.
    pub fn optimize_sockets(&self, group_index: usize) -> Result<BuildView, WorkbenchError> {
        self.edit(|state| state.optimize_sockets(group_index))
    }

    /// Updates the build-wide gem options.
    ///
    /// # Errors
    ///
    /// Returns an error if the active build cannot apply the edit or calculate the result.
    pub fn set_gem_options(&self, options: GemOptions) -> Result<BuildView, WorkbenchError> {
        self.edit(|state| state.set_gem_options(options))
    }

    /// Calculates the stat changes from a proposed skill edit.
    ///
    /// # Errors
    ///
    /// Returns an error if the required build data is unavailable or the calculation fails.
    pub fn preview_skill_edit(
        &self,
        edit: SkillEditPreview,
    ) -> Result<Vec<PreviewStatDelta>, WorkbenchError> {
        let state = self.lock()?;
        state.preview_skill_edit(edit).map_err(WorkbenchError::from)
    }
}
