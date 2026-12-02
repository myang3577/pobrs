//! Switching of the active tree spec, item set, skill set, and config set, and weapon swap.

use pob_core::build_xml::BuildDocument;

use super::AppState;
use super::edit::not_found;
use crate::{AppError, BuildSummary};

/// Checks that a set with this ID exists.
fn require_id<T>(
    kind: &str,
    sets: &[T],
    id: u32,
    id_of: impl Fn(&T) -> u32,
) -> Result<(), AppError> {
    if sets.iter().any(|set| id_of(set) == id) {
        Ok(())
    } else {
        Err(not_found(format!("{kind} {id}")))
    }
}

/// The active item set. Like the calculation, it falls back to the first set.
fn active_item_set_mut(doc: &mut BuildDocument) -> Option<&mut pob_core::build_xml::ItemSet> {
    let index = doc
        .item_sets
        .iter()
        .position(|set| set.id == doc.active_item_set)
        .unwrap_or(0);
    doc.item_sets.get_mut(index)
}

impl AppState {
    /// Runs an undoable edit of the active build and refreshes its summary.
    fn edit_document(
        &mut self,
        edit: impl FnOnce(&mut BuildDocument) -> Result<(), AppError>,
    ) -> Result<(), AppError> {
        self.recorded(|state| {
            let (doc, summary) = state.build.as_mut().ok_or(AppError::NoActiveBuild)?;
            edit(doc)?;
            *summary = BuildSummary::from_document(doc);
            Ok(())
        })
    }

    /// Selects the active passive tree spec by its 1-based position.
    ///
    /// # Errors
    ///
    /// Returns an error if no build is imported or the position is out of range.
    pub fn set_active_spec(&mut self, spec_index: u32) -> Result<(), AppError> {
        self.edit_document(|doc| {
            let in_range = usize::try_from(spec_index)
                .is_ok_and(|index| (1..=doc.specs.len()).contains(&index));
            if !in_range {
                return Err(not_found(format!("tree spec {spec_index}")));
            }
            doc.active_spec = spec_index;
            Ok(())
        })
    }

    /// Selects the active item set by ID.
    ///
    /// # Errors
    ///
    /// Returns an error if no build is imported or no item set has the ID.
    pub fn set_active_item_set(&mut self, set_id: u32) -> Result<(), AppError> {
        self.edit_document(|doc| {
            require_id("item set", &doc.item_sets, set_id, |set| set.id)?;
            doc.active_item_set = set_id;
            Ok(())
        })
    }

    /// Selects the first or second weapon set of the active item set.
    ///
    /// # Errors
    ///
    /// Returns an error if no build is imported or the build has no item set.
    pub fn set_weapon_swap(&mut self, use_second_weapon_set: bool) -> Result<(), AppError> {
        self.edit_document(|doc| {
            let set = active_item_set_mut(doc).ok_or_else(|| not_found("item set"))?;
            set.use_second_weapon_set = use_second_weapon_set;
            Ok(())
        })
    }

    /// Selects the active skill set by ID.
    ///
    /// # Errors
    ///
    /// Returns an error if no build is imported or no skill set has the ID.
    pub fn set_active_skill_set(&mut self, set_id: u32) -> Result<(), AppError> {
        self.edit_document(|doc| {
            require_id("skill set", &doc.skill_sets, set_id, |set| set.id)?;
            doc.active_skill_set = set_id;
            Ok(())
        })
    }

    /// Selects the active config set by ID.
    ///
    /// # Errors
    ///
    /// Returns an error if no build is imported or no config set has the ID.
    pub fn set_active_config_set(&mut self, set_id: u32) -> Result<(), AppError> {
        self.edit_document(|doc| {
            require_id("config set", &doc.config_sets, set_id, |set| set.id)?;
            doc.active_config_set = set_id;
            Ok(())
        })
    }
}
