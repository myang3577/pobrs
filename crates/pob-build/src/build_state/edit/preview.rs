//! Stat comparisons of edits to a copy of the active build.

use pob_core::build_xml::BuildDocument;

use crate::evaluate::stat_deltas;
use crate::{BuildError, BuildState, GameData, PreviewStatDelta, evaluate_build};

impl BuildState {
    /// Compares an edited copy with the cached evaluation of the active build.
    pub(in crate::build_state) fn preview_edit(
        &self,
        mutate: impl FnOnce(&GameData, &mut BuildDocument) -> Result<bool, BuildError>,
    ) -> Result<Vec<PreviewStatDelta>, BuildError> {
        let doc = self.active_build_ref()?;
        let game_data = self
            .game_data(doc.game)
            .ok_or(BuildError::GameDataNotLoaded(doc.game))?;
        let mut candidate = doc.clone();
        if !mutate(game_data, &mut candidate)? {
            return Ok(Vec::new());
        }
        let before = self.evaluate_cached_output(doc, game_data)?;
        let after = evaluate_build(&candidate, game_data)?;
        Ok(stat_deltas(&game_data.display, &before, &after))
    }
}
