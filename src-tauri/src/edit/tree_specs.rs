use pob_workbench::Workbench;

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

use crate::run_blocking;
use pob_app::{NodeDiffPreview, TreeSpecRow, TreeSpecTooltip};
use tauri::State;

#[tauri::command]
pub(crate) async fn list_tree_spec_rows(
    state: State<'_, Workbench>,
) -> Result<Vec<TreeSpecRow>, String> {
    run_blocking(state, Workbench::list_tree_spec_rows).await
}

#[tauri::command]
pub(crate) async fn get_tree_spec_tooltip(
    spec_index: u32,
    state: State<'_, Workbench>,
) -> Result<TreeSpecTooltip, String> {
    run_blocking(state, move |desktop| desktop.tree_spec_tooltip(spec_index)).await
}

#[tauri::command]
pub(crate) async fn preview_node_alone(
    node_id: u32,
    weapon_set: u32,
    state: State<'_, Workbench>,
) -> Result<NodeDiffPreview, String> {
    run_blocking(state, move |desktop| {
        desktop.preview_node_alone(node_id, weapon_set)
    })
    .await
}
