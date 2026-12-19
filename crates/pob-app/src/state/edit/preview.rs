//! Stat comparisons of edits to a copy of the active build.

use pob_core::build_xml::BuildDocument;

use crate::evaluate::stat_deltas;
use crate::{AppError, AppState, GameBundle, PreviewStatDelta, evaluate_build};

impl AppState {
    /// Compares an edited copy with the cached evaluation of the active build.
    pub(in crate::state) fn preview_edit(
        &self,
        mutate: impl FnOnce(&GameBundle, &mut BuildDocument) -> Result<bool, AppError>,
    ) -> Result<Vec<PreviewStatDelta>, AppError> {
        let doc = self.active_build_ref()?;
        let bundle = self
            .bundle(doc.game)
            .ok_or(AppError::BundleNotLoaded(doc.game))?;
        let mut candidate = doc.clone();
        if !mutate(bundle, &mut candidate)? {
            return Ok(Vec::new());
        }
        let before = self.evaluate_cached_output(doc, bundle)?;
        let after = evaluate_build(&candidate, bundle)?;
        Ok(stat_deltas(&bundle.display, &before, &after))
    }
}
