//! Switching all active sets at once and comparing tree specs and builds.

use pob_core::build_xml::BuildDocument;
use pob_core::compare::{BuildDiff, TreeSpecDiff, compare_builds};
use serde::{Deserialize, Serialize};

use super::{spec_pos, sync_active_spec_names};
use crate::{AppError, AppState, BuildSummary, UnifiedCalcOutput, evaluate_build};

/// Active sets that one loadout switch selects. `None` keeps the current selection.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct LoadoutSelection {
    /// 1-based position of the tree spec, as `set_active_spec` takes.
    pub tree_spec: Option<u32>,
    /// Item set ID.
    pub item_set: Option<u32>,
    /// Skill set ID.
    pub skill_set: Option<u32>,
    /// Config set ID.
    pub config_set: Option<u32>,
}

fn missing_set(what: &str, id: u32) -> AppError {
    AppError::InvalidInput(format!("no {what} {id}"))
}

/// Checks that a requested set ID, if any, is one of `ids`.
fn check_set_id(
    requested: Option<u32>,
    what: &str,
    mut ids: impl Iterator<Item = u32>,
) -> Result<(), AppError> {
    match requested {
        Some(id) if !ids.any(|known| known == id) => Err(missing_set(what, id)),
        _ => Ok(()),
    }
}

/// Checks every requested set before the switch changes anything.
fn validate_selection(doc: &BuildDocument, selection: LoadoutSelection) -> Result<(), AppError> {
    if let Some(index) = selection.tree_spec {
        spec_pos(&doc.specs, index).map_err(|_| missing_set("tree spec", index))?;
    }
    check_set_id(
        selection.item_set,
        "item set",
        doc.item_sets.iter().map(|set| set.id),
    )?;
    check_set_id(
        selection.skill_set,
        "skill set",
        doc.skill_sets.iter().map(|set| set.id),
    )?;
    check_set_id(
        selection.config_set,
        "config set",
        doc.config_sets.iter().map(|set| set.id),
    )
}

impl AppState {
    /// Calculates the active build without the stored calculation, for use inside an edit.
    /// `None` when the game data of the build is not loaded.
    fn evaluate_active(&self) -> Result<Option<UnifiedCalcOutput>, AppError> {
        let doc = self.active_build_ref()?;
        self.bundle(doc.game)
            .map(|bundle| evaluate_build(doc, bundle))
            .transpose()
    }

    /// Selects the sets of a loadout in one undoable edit and calculates the build once. The class
    /// follows a new tree spec. A selection that changes nothing records no undo entry. Returns
    /// `None` when the game data of the build is not loaded.
    ///
    /// # Errors
    ///
    /// Returns an error if no build is imported or the calculation fails, and
    /// [`AppError::InvalidInput`] if a requested set does not exist. The build stays unchanged.
    pub fn switch_loadout(
        &mut self,
        selection: LoadoutSelection,
    ) -> Result<Option<UnifiedCalcOutput>, AppError> {
        let doc = self.active_build_ref()?;
        validate_selection(doc, selection)?;
        let spec_changed = selection.tree_spec.is_some_and(|id| id != doc.active_spec);
        let output = self.recorded(|state| {
            let (doc, summary) = state.build.as_mut().ok_or(AppError::NoActiveBuild)?;
            doc.active_spec = selection.tree_spec.unwrap_or(doc.active_spec);
            doc.active_item_set = selection.item_set.unwrap_or(doc.active_item_set);
            doc.active_skill_set = selection.skill_set.unwrap_or(doc.active_skill_set);
            doc.active_config_set = selection.config_set.unwrap_or(doc.active_config_set);
            if spec_changed {
                sync_active_spec_names(state)?;
            } else {
                *summary = BuildSummary::from_document(doc);
            }
            state.evaluate_active()
        })?;
        if let Some(output) = &output {
            self.store_active_output(output);
        }
        Ok(output)
    }

    /// Compares two tree specs of the active build by their 1-based positions.
    ///
    /// # Errors
    ///
    /// Returns an error if no build is imported or a position is out of range.
    pub fn compare_tree_specs(
        &self,
        base_spec_index: u32,
        target_spec_index: u32,
    ) -> Result<TreeSpecDiff, AppError> {
        let specs = &self.active_build_ref()?.specs;
        let base = &specs[spec_pos(specs, base_spec_index)?];
        let target = &specs[spec_pos(specs, target_spec_index)?];
        Ok(pob_core::compare::compare_tree_specs(base, target))
    }

    /// Compares the active build with `target`.
    ///
    /// When `target_eval` is given and the game data is loaded, the diff also has the stat
    /// changes from the calculated active build to `target_eval`.
    ///
    /// # Errors
    ///
    /// Returns an error if no build is imported or the calculation of the active build fails,
    /// and [`AppError::InvalidInput`] if `target` or `target_eval` belongs to another game.
    pub fn compare_with_document(
        &self,
        target: &BuildDocument,
        target_eval: Option<&UnifiedCalcOutput>,
    ) -> Result<BuildDiff, AppError> {
        let doc = self.active_build_ref()?;
        let mut target_games =
            std::iter::once(target.game).chain(target_eval.map(|eval| eval.game));
        if let Some(other) = target_games.find(|&game| game != doc.game) {
            return Err(AppError::InvalidInput(format!(
                "cannot compare a {} build with {} data",
                doc.game.display_name(),
                other.display_name()
            )));
        }
        let base_eval = match target_eval {
            Some(_) => self.evaluate_active()?,
            None => None,
        };
        Ok(compare_builds(
            doc,
            target,
            base_eval.as_ref().map(|eval| &eval.stats),
            target_eval.map(|eval| &eval.stats),
        ))
    }
}
