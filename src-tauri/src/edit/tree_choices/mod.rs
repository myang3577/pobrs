//! Tauri commands for the choices that the user makes on passive tree nodes.

#[cfg(test)]
mod jewels_tests;
#[cfg(test)]
mod tests;

use pob_app::{NodeDiffPreview, PassiveAttribute};
use serde::Deserialize;
use tauri::State;

use crate::{BuildView, DesktopState, run_blocking};

/// A choice on the active passive tree.
#[derive(Debug, Clone, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub(crate) enum TreeChoice {
    /// Effect of an allocated mastery. `None` clears it.
    Mastery {
        node_id: u32,
        effect_id: Option<u32>,
    },
    /// Jewel in an allocated socket. `None` empties it.
    Jewel { node_id: u32, item_id: Option<u32> },
    /// Attribute that newly allocated attribute nodes give (`PoE` 2).
    PathAttribute { attribute: PassiveAttribute },
    /// Attribute of an allocated attribute node (`PoE` 2).
    NodeAttribute {
        node_id: u32,
        attribute: PassiveAttribute,
    },
}

/// A choice whose stat change the UI shows before the user makes it.
#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub(crate) enum TreeChoicePreview {
    /// Effect of a mastery.
    Mastery { node_id: u32, effect_id: u32 },
}

impl DesktopState {
    pub(crate) fn make_tree_choice(&self, choice: &TreeChoice) -> Result<BuildView, String> {
        self.edit(|state| match *choice {
            TreeChoice::Mastery { node_id, effect_id } => {
                state.set_mastery_effect(node_id, effect_id)
            }
            TreeChoice::Jewel { node_id, item_id } => state.set_tree_jewel(node_id, item_id),
            TreeChoice::PathAttribute { attribute } => {
                state.set_path_attribute(attribute);
                Ok(())
            }
            TreeChoice::NodeAttribute { node_id, attribute } => {
                state.set_node_attribute(node_id, attribute)
            }
        })
    }

    pub(crate) fn preview_tree_choice(
        &self,
        choice: TreeChoicePreview,
    ) -> Result<NodeDiffPreview, String> {
        let state = self.lock()?;
        match choice {
            TreeChoicePreview::Mastery { node_id, effect_id } => {
                state.preview_mastery_effect(node_id, effect_id)
            }
        }
        .map_err(|err| err.to_string())
    }
}

#[tauri::command]
pub(crate) async fn make_tree_choice(
    choice: TreeChoice,
    state: State<'_, DesktopState>,
) -> Result<BuildView, String> {
    run_blocking(state, move |desktop| desktop.make_tree_choice(&choice)).await
}

#[tauri::command]
pub(crate) async fn preview_tree_choice(
    choice: TreeChoicePreview,
    state: State<'_, DesktopState>,
) -> Result<NodeDiffPreview, String> {
    run_blocking(state, move |desktop| desktop.preview_tree_choice(choice)).await
}
