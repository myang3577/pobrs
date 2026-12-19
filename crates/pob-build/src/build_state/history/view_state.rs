//! The view state that a save writes: the passive tree view, the stat difference toggles, the
//! skill, the options, and the sections of the Calcs tab, and the state of the timeless jewel seed
//! finder.

use pob_core::CalcMode;
use pob_core::build_xml::{BuildDocument, TimelessFinderState, TreeViewState};

use crate::{BuildError, BuildState};

impl BuildState {
    /// Changes the active build and its undo and redo snapshots, so that undo does not revert the
    /// change. Upstream does not record a change of the view either. The build is unsaved while
    /// the change differs from the saved build, as with the search of the tree (`searchFlag`) and
    /// the skill of the Calcs tab (`modFlag`).
    fn change_view(&mut self, change: impl Fn(&mut BuildDocument)) -> Result<(), BuildError> {
        change(self.active_build_mut()?);
        self.history.change_steps(&change);
        Ok(())
    }

    /// Like [`Self::change_view`], for a change that does not make the build unsaved, such as the
    /// zoom of the tree.
    fn change_saved_view(&mut self, change: impl Fn(&mut BuildDocument)) -> Result<(), BuildError> {
        self.change_view(&change)?;
        self.history.change_clean(&change);
        Ok(())
    }

    /// Sets the view of the passive tree (`<TreeView>`). It keeps the unmodeled XML data. Only a
    /// change of the search makes the build unsaved.
    ///
    /// # Errors
    ///
    /// Returns an error if no build is imported or a number is not finite.
    pub fn set_tree_view(&mut self, view: &TreeViewState) -> Result<(), BuildError> {
        if ![view.zoom_level, view.zoom_x, view.zoom_y]
            .iter()
            .all(|value| value.is_finite())
        {
            return Err(BuildError::InvalidInput(format!(
                "the tree view {view:?} is not finite"
            )));
        }
        self.change_view(|doc| {
            doc.tree_view = TreeViewState {
                unmodeled: doc.tree_view.unmodeled.clone(),
                ..view.clone()
            };
        })?;
        self.history.change_clean(&|doc: &mut BuildDocument| {
            doc.tree_view = TreeViewState {
                search: std::mem::take(&mut doc.tree_view.search),
                unmodeled: doc.tree_view.unmodeled.clone(),
                ..view.clone()
            };
        });
        Ok(())
    }

    /// Sets whether item tooltips show the stat differences (`<Items showStatDifferences>`).
    ///
    /// # Errors
    ///
    /// Returns an error if no build is imported.
    pub fn set_item_stat_differences(&mut self, show: bool) -> Result<(), BuildError> {
        self.change_saved_view(|doc| doc.show_item_stat_differences = show)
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
    ) -> Result<(), BuildError> {
        self.change_saved_view(|doc| doc.calcs.set_collapsed(id, subsection, collapsed))
    }

    /// Sets the skill group and the options of the Calcs tab. Upstream records it in the undo
    /// history of the Calcs tab; `pobrs` has one history for the build, so it is a view change.
    /// It makes the build unsaved (`modFlag`).
    ///
    /// # Errors
    ///
    /// Returns an error if no build is imported or `skill_number` is 0.
    pub fn set_calcs_skill(
        &mut self,
        skill_number: u32,
        buff_mode: CalcMode,
        show_minion: bool,
    ) -> Result<(), BuildError> {
        if skill_number == 0 {
            return Err(BuildError::InvalidInput(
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

    /// Sets the state of the timeless jewel seed finder (`<TimelessData>`). It keeps the
    /// unmodeled XML data. Upstream sets no `modFlag` for the Node Distance, the Devotion
    /// modifiers, and the fallback weight mode, so only a change of the other options makes the
    /// build unsaved.
    ///
    /// # Errors
    ///
    /// Returns an error if no build is imported.
    pub fn set_timeless_finder(&mut self, state: &TimelessFinderState) -> Result<(), BuildError> {
        self.change_view(|doc| {
            doc.meta.timeless = TimelessFinderState {
                unmodeled: doc.meta.timeless.unmodeled.clone(),
                ..state.clone()
            };
        })?;
        self.history.change_clean(&|doc: &mut BuildDocument| {
            let saved = &mut doc.meta.timeless;
            saved.devotion_variants = state.devotion_variants;
            saved.fallback_weight_mode = state.fallback_weight_mode;
            saved.socket_filter_distance = state.socket_filter_distance;
        });
        Ok(())
    }
}
