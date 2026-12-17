use pob_workbench::{BuildView, Workbench};

use crate::run_blocking;
use pob_app::NodeDiffPreview;
use pob_workbench::edit::tree_choices::TreeChoice;
use pob_workbench::edit::tree_choices::TreeChoicePreview;
use tauri::State;

#[tauri::command]
pub(crate) async fn make_tree_choice(
    choice: TreeChoice,
    state: State<'_, Workbench>,
) -> Result<BuildView, String> {
    run_blocking(state, move |desktop| desktop.make_tree_choice(&choice)).await
}

#[tauri::command]
pub(crate) async fn preview_tree_choice(
    choice: TreeChoicePreview,
    state: State<'_, Workbench>,
) -> Result<NodeDiffPreview, String> {
    run_blocking(state, move |desktop| desktop.preview_tree_choice(&choice)).await
}
