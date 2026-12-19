//! The notes and the setting that the build planner file of `PoE` 2 reads.

use crate::WorkbenchError;

use pob_build::{PlannerNote, PlannerNoteTarget};

use crate::{BuildView, Workbench};

impl Workbench {
    /// The note of `target`, with the generated text of the item in a slot.
    ///
    /// # Errors
    ///
    /// Returns an error if the required build data is unavailable or the calculation fails.
    pub fn build_planner_note(
        &self,
        target: &PlannerNoteTarget,
    ) -> Result<PlannerNote, WorkbenchError> {
        self.lock()?
            .build_planner_note(target)
            .map_err(WorkbenchError::from)
    }

    /// Sets the note of `target`. An empty note removes it.
    ///
    /// # Errors
    ///
    /// Returns an error if the active build cannot apply the edit or calculate the result.
    pub fn set_build_planner_note(
        &self,
        target: &PlannerNoteTarget,
        note: String,
    ) -> Result<BuildView, WorkbenchError> {
        self.edit(|app| app.set_build_planner_note(target, note))
    }

    /// Sets whether an item slot without a note gets generated item text.
    ///
    /// # Errors
    ///
    /// Returns an error if the active build cannot apply the edit or calculate the result.
    pub fn set_build_planner_generated_item_text(
        &self,
        on: bool,
    ) -> Result<BuildView, WorkbenchError> {
        self.edit(|app| app.set_build_planner_generated_item_text(on))
    }
}
