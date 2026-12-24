//! Active build session flags exposed flat on [`crate::BuildView`].

use pob_build::{BuildState, PassiveAttribute};

/// Undo/redo, unsaved-change, saved-name, attribute choice, and class state of the active build.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SessionView {
    /// Identifies the open build. A switch to the other game and back keeps it.
    pub open_build_id: u64,
    /// Whether an edit can be undone.
    pub can_undo: bool,
    /// Whether an undone edit can be redone.
    pub can_redo: bool,
    /// Whether the active build differs from its last saved, loaded, or imported state.
    pub is_dirty: bool,
    /// Saved build name when loaded from or saved to the saved-builds store.
    pub active_build_name: Option<String>,
    /// Attribute that newly allocated attribute nodes give (`PoE` 2).
    pub path_attribute: PassiveAttribute,
    /// IDs of the classes that the user can select without the loss of allocated nodes.
    pub connected_classes: Vec<u32>,
}

impl SessionView {
    /// Snapshots the active session state.
    #[must_use]
    pub(crate) fn of(state: &BuildState) -> Self {
        Self {
            open_build_id: state.open_build_id(),
            can_undo: state.can_undo(),
            can_redo: state.can_redo(),
            is_dirty: state.is_dirty(),
            active_build_name: state.active_build_name().map(str::to_owned),
            path_attribute: state.path_attribute(),
            connected_classes: state.connected_classes().unwrap_or_default(),
        }
    }
}
