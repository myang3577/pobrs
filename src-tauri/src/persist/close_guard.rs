//! Native confirmation guard when closing a window with unsaved build changes.

use tauri::{Manager, Window, WindowEvent};
use tauri_plugin_dialog::{DialogExt, MessageDialogButtons, MessageDialogKind};

use crate::DesktopState;

/// Intercepts window close requests when the active build has unsaved changes.
pub(crate) fn handle_window_event(window: &Window, event: &WindowEvent) {
    let WindowEvent::CloseRequested { api, .. } = event else {
        return;
    };
    let Some(state) = window.try_state::<DesktopState>() else {
        return;
    };
    if !state.is_dirty() {
        return;
    }
    api.prevent_close();
    let target = window.clone();
    window
        .dialog()
        .message("Discard unsaved changes?")
        .title("Unsaved Changes")
        .kind(MessageDialogKind::Warning)
        .buttons(MessageDialogButtons::OkCancelCustom(
            "Discard".to_owned(),
            "Cancel".to_owned(),
        ))
        .parent(window)
        .show(move |confirmed| {
            if confirmed {
                let _ = target.destroy();
            }
        });
}
