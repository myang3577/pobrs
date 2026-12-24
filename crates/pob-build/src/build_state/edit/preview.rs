//! Stat comparisons of edits to a copy of the active build.

use pob_core::build_xml::BuildDocument;

use crate::evaluate::stat_deltas;
use crate::{
    BuildError, BuildState, GameData, PreviewStatDelta, UnifiedCalcOutput, evaluate_build,
};

impl BuildState {
    /// Compares an edited copy with the cached evaluation of the active build.
    pub(in crate::build_state) fn preview_edit(
        &self,
        mutate: impl FnOnce(&GameData, &mut BuildDocument) -> Result<bool, BuildError>,
    ) -> Result<Vec<PreviewStatDelta>, BuildError> {
        let (doc, game_data) = self.active_build_and_data()?;
        let mut candidate = doc.clone();
        if !mutate(game_data, &mut candidate)? {
            return Ok(Vec::new());
        }
        let before = self.evaluate_cached_output(doc, game_data)?;
        let after = evaluate_build(&candidate, game_data)?;
        Ok(stat_deltas(&game_data.display, &before, &after))
    }

    /// A new state with a copy of the active build and the same game data, without undo
    /// history. Edits of the copy do not change `self`.
    ///
    /// # Errors
    ///
    /// Returns an error if no build is imported.
    pub fn copy_active_build(&self) -> Result<Self, BuildError> {
        let (doc, summary) = self.open.build.clone().ok_or(BuildError::NoActiveBuild)?;
        let mut copy = Self::new();
        copy.poe1_data.clone_from(&self.poe1_data);
        copy.poe2_data.clone_from(&self.poe2_data);
        copy.replace_build(doc, summary, false);
        copy.open.path_attribute = self.open.path_attribute;
        Ok(copy)
    }

    /// The changes of the sidebar stats from `before`, a calculation of an earlier state of the
    /// build, to the active build.
    ///
    /// # Errors
    ///
    /// Returns an error if no build is imported, its game data is not loaded, or the calculation
    /// fails.
    pub fn stat_changes_since(
        &self,
        before: &UnifiedCalcOutput,
    ) -> Result<Vec<PreviewStatDelta>, BuildError> {
        let (doc, game_data) = self.active_build_and_data()?;
        let after = self.evaluate_cached_output(doc, game_data)?;
        Ok(stat_deltas(&game_data.display, before, &after))
    }
}
