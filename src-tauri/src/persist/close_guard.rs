//! Native confirmation guard when closing a window or quitting with unsaved build changes.

use tauri::{AppHandle, Manager, RunEvent, Window, WindowEvent};
use tauri_plugin_dialog::{
    DialogExt, MessageDialogButtons, MessageDialogKind, MessageDialogResult,
};

use crate::Workbench;
use pob_workbench::settings::CloseGuard;

/// Menu item ID of the guarded Quit item that replaces the default macOS Quit item.
const QUIT_MENU_ID: &str = "guarded-quit";
const SAVE: &str = "Save";
const DO_NOT_SAVE: &str = "Don't Save";
const CANCEL: &str = "Cancel";
/// Asks the UI to name and save the build, and then to close the app. The UI listens to the event.
const SAVE_AND_CLOSE_SCRIPT: &str = "window.dispatchEvent(new Event('pobrs-save-and-close'))";

/// The answer to the question about unsaved changes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Answer {
    Save,
    DoNotSave,
    Cancel,
}

impl From<MessageDialogResult> for Answer {
    fn from(result: MessageDialogResult) -> Self {
        match result {
            MessageDialogResult::Yes | MessageDialogResult::Ok => Self::Save,
            MessageDialogResult::No => Self::DoNotSave,
            MessageDialogResult::Custom(label) if label == SAVE => Self::Save,
            MessageDialogResult::Custom(label) if label == DO_NOT_SAVE => Self::DoNotSave,
            MessageDialogResult::Custom(_) | MessageDialogResult::Cancel => Self::Cancel,
        }
    }
}

/// Returns whether closing or quitting the app must ask the user first.
fn must_prompt(app: &AppHandle) -> bool {
    let state = app.try_state::<Workbench>();
    app.try_state::<CloseGuard>()
        .is_some_and(|guard| guard.must_prompt(state.as_deref()))
}

fn message_dialog(
    app: &AppHandle,
    message: String,
    title: &str,
) -> tauri_plugin_dialog::MessageDialogBuilder<tauri::Wry> {
    let mut dialog = app
        .dialog()
        .message(message)
        .title(title)
        .kind(MessageDialogKind::Warning);
    if let Some(window) = app.webview_windows().into_values().next() {
        dialog = dialog.parent(&window);
    }
    dialog
}

/// Saves the build before the app closes. Returns whether the app can close now. A build without
/// a name stays open, and the UI asks for the name.
fn save_before_close(app: &AppHandle) -> bool {
    let Some(state) = app.try_state::<Workbench>() else {
        return true;
    };
    match state.save_active_build() {
        Ok(true) => true,
        Ok(false) => {
            for window in app.webview_windows().into_values() {
                let _ = window.eval(SAVE_AND_CLOSE_SCRIPT);
            }
            false
        }
        Err(message) => {
            message_dialog(app, message.to_string(), "The build is not saved").show(|_| {});
            false
        }
    }
}

/// Asks the user to save unsaved changes, as upstream does. `on_close` runs only when the app can
/// close. Nothing happens while the question is already open.
fn prompt_save(app: &AppHandle, on_close: impl FnOnce(&AppHandle) + Send + 'static) {
    let Some(lease) = app
        .try_state::<CloseGuard>()
        .and_then(|guard| guard.open_prompt())
    else {
        return;
    };
    let handle = app.clone();
    message_dialog(
        app,
        "This build has unsaved changes.\nDo you want to save them before exiting?".to_owned(),
        "Save Changes",
    )
    .buttons(MessageDialogButtons::YesNoCancelCustom(
        SAVE.to_owned(),
        DO_NOT_SAVE.to_owned(),
        CANCEL.to_owned(),
    ))
    .show_with_result(move |result| {
        let can_close = match Answer::from(result) {
            Answer::Save => save_before_close(&handle),
            Answer::DoNotSave => true,
            Answer::Cancel => false,
        };
        lease.close(can_close);
        if can_close {
            on_close(&handle);
        }
    });
}

/// Quits the app, first asking to save unsaved changes when the build is dirty.
fn request_exit(app: &AppHandle) {
    if must_prompt(app) {
        prompt_save(app, |handle| handle.exit(0));
    } else {
        app.exit(0);
    }
}

/// Intercepts window close requests when the active build has unsaved changes.
pub(crate) fn handle_window_event(window: &Window, event: &WindowEvent) {
    let WindowEvent::CloseRequested { api, .. } = event else {
        return;
    };
    if !must_prompt(window.app_handle()) {
        return;
    }
    api.prevent_close();
    let target = window.clone();
    prompt_save(window.app_handle(), move |_| {
        let _ = target.destroy();
    });
}

/// Intercepts app exit requests, such as the last window closing or a system quit, when the
/// active build has unsaved changes.
pub(crate) fn handle_run_event(app: &AppHandle, event: &RunEvent) {
    let RunEvent::ExitRequested { api, .. } = event else {
        return;
    };
    if must_prompt(app) {
        api.prevent_exit();
        prompt_save(app, |handle| handle.exit(0));
    }
}

/// Builds the default menu with a guarded Quit item. The default macOS Quit item terminates the
/// app directly, without a close or exit request that the guard can stop.
///
/// # Errors
///
/// Returns an error if a menu item cannot be created.
#[cfg(target_os = "macos")]
pub(crate) fn guarded_menu(app: &AppHandle) -> tauri::Result<tauri::menu::Menu<tauri::Wry>> {
    use tauri::menu::{Menu, MenuItem, MenuItemKind};

    let menu = Menu::default(app)?;
    let app_menu = menu.items()?.into_iter().find_map(|item| match item {
        MenuItemKind::Submenu(submenu) => Some(submenu),
        _ => None,
    });
    if let Some(app_menu) = app_menu {
        let last = app_menu.items()?.len().saturating_sub(1);
        app_menu.remove_at(last)?;
        let quit = MenuItem::with_id(app, QUIT_MENU_ID, "Quit", true, Some("CmdOrCtrl+Q"))?;
        app_menu.append(&quit)?;
    }
    Ok(menu)
}

/// Handles the guarded Quit menu item.
pub(crate) fn handle_menu_event(app: &AppHandle, event: &tauri::menu::MenuEvent) {
    if event.id() == QUIT_MENU_ID {
        request_exit(app);
    }
}

/// Quits the app after a save that the UI did. It asks first when the build is dirty again.
#[tauri::command]
pub(crate) async fn close_app(app: AppHandle) {
    request_exit(&app);
}

#[cfg(test)]
mod tests {
    use super::{Answer, CANCEL, DO_NOT_SAVE, SAVE};
    use tauri_plugin_dialog::MessageDialogResult;

    #[test]
    fn only_the_save_and_do_not_save_buttons_close_the_app() {
        let custom = |label: &str| Answer::from(MessageDialogResult::Custom(label.to_owned()));
        assert_eq!(custom(SAVE), Answer::Save);
        assert_eq!(custom(DO_NOT_SAVE), Answer::DoNotSave);
        assert_eq!(custom(CANCEL), Answer::Cancel);
        assert_eq!(custom("Other"), Answer::Cancel);
        assert_eq!(Answer::from(MessageDialogResult::Yes), Answer::Save);
        assert_eq!(Answer::from(MessageDialogResult::No), Answer::DoNotSave);
        assert_eq!(Answer::from(MessageDialogResult::default()), Answer::Cancel);
    }
}
