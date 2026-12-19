//! Author notes on `PoE` 2 passive nodes (`PassiveTreeView.lua`: Shift + right-click).

use pob_core::Game;

use super::tattoos::spec_of;
use crate::build_state::edit::not_found;
use crate::{BuildError, BuildState};

impl BuildState {
    /// Sets the author note of a node of the active spec. Blank text removes the note. The node
    /// does not have to be allocated.
    ///
    /// # Errors
    ///
    /// Returns an error if no build is imported or the build has no passive spec,
    /// [`BuildError::InvalidInput`] for a `PoE` 1 build, which has no node notes, and
    /// [`BuildError::NotFound`] if the loaded tree has no such node.
    pub fn set_node_note(&mut self, node_id: u32, text: &str) -> Result<(), BuildError> {
        if self.active_build_ref()?.game != Game::Poe2 {
            return Err(BuildError::InvalidInput(
                "only PoE 2 builds have node notes".to_owned(),
            ));
        }
        if let Some(tree) = self.active_tree()?
            && tree.node(node_id).is_none()
        {
            return Err(not_found(format_args!("passive node {node_id}")));
        }
        self.recorded(|state| {
            let notes = &mut spec_of(state.active_build_mut()?)?.node_notes;
            if text.trim().is_empty() {
                notes.remove(&node_id);
            } else {
                notes.insert(node_id, text.to_owned());
            }
            Ok(())
        })
    }
}
