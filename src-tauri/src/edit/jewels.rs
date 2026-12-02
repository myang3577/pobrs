//! Tauri command that sockets jewels into passive tree sockets.

use tauri::State;

use crate::{BuildView, DesktopState, run_blocking};

impl DesktopState {
    pub(crate) fn set_tree_jewel(
        &self,
        node_id: u32,
        item_id: Option<u32>,
    ) -> Result<BuildView, String> {
        self.edit(|state| state.set_tree_jewel(node_id, item_id))
    }
}

#[tauri::command]
pub(crate) async fn set_tree_jewel(
    node_id: u32,
    item_id: Option<u32>,
    state: State<'_, DesktopState>,
) -> Result<BuildView, String> {
    run_blocking(state, move |desktop| {
        desktop.set_tree_jewel(node_id, item_id)
    })
    .await
}
