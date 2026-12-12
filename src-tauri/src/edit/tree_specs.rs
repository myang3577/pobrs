//! Tauri commands that read the tree spec list and the spec tooltip, and that preview one passive
//! node alone.

use pob_app::{NodeDiffPreview, TreeSpecRow, TreeSpecTooltip};
use tauri::State;

use crate::{DesktopState, run_blocking};

/// Makes the handler of the given commands and of the commands for the tree spec list and the
/// node tooltip.
macro_rules! with_tree_spec_commands {
    ($($command:tt)*) => {
        edit::skills::with_skill_commands![
            $($command)*
            edit::tree_specs::list_tree_spec_rows,
            edit::tree_specs::get_tree_spec_tooltip,
            edit::tree_specs::preview_node_alone,
        ]
    };
}
pub(crate) use with_tree_spec_commands;

impl DesktopState {
    pub(crate) fn list_tree_spec_rows(&self) -> Result<Vec<TreeSpecRow>, String> {
        self.lock()?
            .list_tree_spec_rows()
            .map_err(|err| err.to_string())
    }

    pub(crate) fn tree_spec_tooltip(&self, spec_index: u32) -> Result<TreeSpecTooltip, String> {
        self.lock()?
            .tree_spec_tooltip(spec_index)
            .map_err(|err| err.to_string())
    }

    pub(crate) fn preview_node_alone(
        &self,
        node_id: u32,
        weapon_set: u32,
    ) -> Result<NodeDiffPreview, String> {
        self.lock()?
            .preview_node_alone(node_id, weapon_set)
            .map_err(|err| err.to_string())
    }
}

#[tauri::command]
pub(crate) async fn list_tree_spec_rows(
    state: State<'_, DesktopState>,
) -> Result<Vec<TreeSpecRow>, String> {
    run_blocking(state, DesktopState::list_tree_spec_rows).await
}

#[tauri::command]
pub(crate) async fn get_tree_spec_tooltip(
    spec_index: u32,
    state: State<'_, DesktopState>,
) -> Result<TreeSpecTooltip, String> {
    run_blocking(state, move |desktop| desktop.tree_spec_tooltip(spec_index)).await
}

#[tauri::command]
pub(crate) async fn preview_node_alone(
    node_id: u32,
    weapon_set: u32,
    state: State<'_, DesktopState>,
) -> Result<NodeDiffPreview, String> {
    run_blocking(state, move |desktop| {
        desktop.preview_node_alone(node_id, weapon_set)
    })
    .await
}
