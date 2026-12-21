//! Reorder of tree specs, item sets, skill sets, and config sets, as the set managers of upstream
//! do by drag and drop (`SkillSetListControl`, `ItemSetListControl`, `ConfigSetListControl`,
//! `PassiveSpecListControl`).

use pob_core::build_xml::BuildDocument;

use super::{NamedSet, SetKind, spec_pos};
use crate::build_state::edit::not_found;
use crate::{BuildError, BuildState};

#[cfg(test)]
mod tests;

/// The 0-based index of the 1-based `position` in a list of `len` entries.
fn index_of(position: u32, len: usize, label: &str) -> Result<usize, BuildError> {
    usize::try_from(position)
        .ok()
        .and_then(|position| position.checked_sub(1))
        .filter(|&index| index < len)
        .ok_or_else(|| not_found(format!("{label} at position {position}")))
}

/// Moves the set at 1-based `from` to `to`. The sets keep their IDs, so the active set stays
/// active.
fn move_id_set<T: NamedSet>(sets: &mut Vec<T>, from: u32, to: u32) -> Result<(), BuildError> {
    let source = index_of(from, sets.len(), T::KIND_LABEL)?;
    let target = index_of(to, sets.len(), T::KIND_LABEL)?;
    let set = sets.remove(source);
    sets.insert(target, set);
    Ok(())
}

/// Moves the tree spec at 1-based `from` to `to`. A spec ID is its position, so the active
/// position follows the active spec.
fn move_tree_spec(doc: &mut BuildDocument, from: u32, to: u32) -> Result<(), BuildError> {
    let source = spec_pos(&doc.specs, from)?;
    let target = spec_pos(&doc.specs, to)?;
    let spec = doc.specs.remove(source);
    doc.specs.insert(target, spec);
    let active = doc.active_spec;
    doc.active_spec = if active == from {
        to
    } else if from < active && active <= to {
        active - 1
    } else if to <= active && active < from {
        active + 1
    } else {
        active
    };
    Ok(())
}

impl BuildState {
    /// Moves the set of `kind` at the 1-based position `from` to the position `to`, in one
    /// undoable edit. The active set stays active. The saved file keeps the new order.
    ///
    /// # Errors
    ///
    /// Returns an error if no build is imported or a position is out of range.
    pub fn move_set(&mut self, kind: SetKind, from: u32, to: u32) -> Result<(), BuildError> {
        self.edit_document(|doc| match kind {
            SetKind::TreeSpec => move_tree_spec(doc, from, to),
            SetKind::ItemSet => move_id_set(&mut doc.item_sets, from, to),
            SetKind::SkillSet => move_id_set(&mut doc.skill_sets, from, to),
            SetKind::ConfigSet => move_id_set(&mut doc.config_sets, from, to),
        })
    }
}
