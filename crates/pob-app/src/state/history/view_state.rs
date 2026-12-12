//! The view state that a save writes: the passive tree view, the stat difference toggles, and the
//! skill, the options, and the sections of the Calcs tab.

use pob_core::CalcMode;
use pob_core::build_xml::{BuildDocument, TreeViewState};

use crate::{AppError, AppState};

impl AppState {
    /// Changes the active build and its history, so that the change does not make the build
    /// unsaved and undo does not revert it. Upstream does not record a change of the view either.
    fn change_view(&mut self, change: impl Fn(&mut BuildDocument)) -> Result<(), AppError> {
        change(self.active_build_mut()?);
        self.history.change_all(&change);
        Ok(())
    }

    /// Sets the view of the passive tree (`<TreeView>`). It keeps the unmodelled XML data.
    ///
    /// # Errors
    ///
    /// Returns an error if no build is imported or a number is not finite.
    pub fn set_tree_view(&mut self, view: &TreeViewState) -> Result<(), AppError> {
        if ![view.zoom_level, view.zoom_x, view.zoom_y]
            .iter()
            .all(|value| value.is_finite())
        {
            return Err(AppError::InvalidInput(format!(
                "the tree view {view:?} is not finite"
            )));
        }
        self.change_view(|doc| {
            doc.tree_view = TreeViewState {
                unmodelled: doc.tree_view.unmodelled.clone(),
                ..view.clone()
            };
        })
    }

    /// Sets whether item tooltips show the stat differences (`<Items showStatDifferences>`).
    ///
    /// # Errors
    ///
    /// Returns an error if no build is imported.
    pub fn set_item_stat_differences(&mut self, show: bool) -> Result<(), AppError> {
        self.change_view(|doc| doc.show_item_stat_differences = show)
    }

    /// Sets whether a sub-section of the Calcs tab is collapsed. `subsection` is the ID of
    /// [`pob_core::build_xml::calcs_subsection_id`].
    ///
    /// # Errors
    ///
    /// Returns an error if no build is imported.
    pub fn set_calcs_section_collapsed(
        &mut self,
        id: &str,
        subsection: &str,
        collapsed: bool,
    ) -> Result<(), AppError> {
        self.change_view(|doc| doc.calcs.set_collapsed(id, subsection, collapsed))
    }

    /// Sets the skill group and the options of the Calcs tab. Upstream records it in the undo
    /// history of the Calcs tab; `pobrs` has one history for the build, so it is a view change.
    ///
    /// # Errors
    ///
    /// Returns an error if no build is imported or `skill_number` is 0.
    pub fn set_calcs_skill(
        &mut self,
        skill_number: u32,
        buff_mode: CalcMode,
        show_minion: bool,
    ) -> Result<(), AppError> {
        if skill_number == 0 {
            return Err(AppError::InvalidInput(
                "the skill number of the Calcs tab starts at 1".to_owned(),
            ));
        }
        self.change_view(|doc| {
            let calcs = &mut doc.calcs;
            calcs.skill_number = skill_number;
            calcs.buff_mode = buff_mode;
            // Upstream saves the option only after it is set.
            if show_minion || calcs.show_minion.is_some() {
                calcs.show_minion = Some(show_minion);
            }
        })
    }
}
