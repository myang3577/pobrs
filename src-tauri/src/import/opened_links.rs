//! Build links received by the desktop shell.

use tauri::{AppHandle, Manager};

pub(crate) use pob_workbench::import::OpenedLinks;

/// Keeps the protocol links that macOS sends while the app runs.
#[cfg(target_os = "macos")]
pub(crate) fn handle_run_event(app: &AppHandle, event: &tauri::RunEvent) {
    if let tauri::RunEvent::Opened { urls } = event {
        app.state::<OpenedLinks>().push(urls);
    }
}

#[tauri::command]
pub(crate) async fn take_opened_links(app: AppHandle) -> Vec<String> {
    app.state::<OpenedLinks>().take()
}
