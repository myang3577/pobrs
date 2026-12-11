//! Native confirmation guard when closing a window or quitting with unsaved build changes.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use tauri::{AppHandle, Manager, RunEvent, Window, WindowEvent};
use tauri_plugin_dialog::{
    DialogExt, MessageDialogButtons, MessageDialogKind, MessageDialogResult,
};

use crate::DesktopState;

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

#[derive(Debug, Default)]
struct GuardFlags {
    close_confirmed: AtomicBool,
    prompt_open: AtomicBool,
}

/// Records that the user answered the question about unsaved changes, so the close or exit that
/// follows does not ask again, and whether the question is open.
#[derive(Debug, Default)]
pub(crate) struct CloseGuard {
    flags: Arc<GuardFlags>,
}

/// The open question. Dropping it closes the prompt, so a dialog that drops its callback
/// without a call does not block closing and quitting for good.
#[derive(Debug)]
struct PromptLease {
    flags: Arc<GuardFlags>,
}

impl PromptLease {
    /// Records the answer of the prompt and closes it.
    fn close(self, confirmed: bool) {
        if confirmed {
            self.flags.close_confirmed.store(true, Ordering::SeqCst);
        }
    }
}

impl Drop for PromptLease {
    fn drop(&mut self) {
        self.flags.prompt_open.store(false, Ordering::SeqCst);
    }
}

impl CloseGuard {
    /// Marks the question open. Returns `None` when it is already open, so a second close
    /// or quit request does not show a second prompt.
    fn open_prompt(&self) -> Option<PromptLease> {
        self.flags
            .prompt_open
            .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
            .ok()
            .map(|_| PromptLease {
                flags: Arc::clone(&self.flags),
            })
    }

    /// Returns whether closing or quitting must ask the user first.
    pub(crate) fn must_prompt(&self, state: Option<&DesktopState>) -> bool {
        !self.flags.close_confirmed.load(Ordering::SeqCst)
            && state.is_some_and(DesktopState::is_dirty)
    }
}

/// Returns whether closing or quitting the app must ask the user first.
fn must_prompt(app: &AppHandle) -> bool {
    let state = app.try_state::<DesktopState>();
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
    let Some(state) = app.try_state::<DesktopState>() else {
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
            message_dialog(app, message, "The build is not saved").show(|_| {});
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
    use std::sync::atomic::Ordering;

    use tauri_plugin_dialog::MessageDialogResult;

    use super::{Answer, CANCEL, CloseGuard, DO_NOT_SAVE, SAVE};
    use crate::tests::loaded_state;

    #[test]
    fn prompts_only_for_a_dirty_build_until_the_close_is_confirmed() -> Result<(), String> {
        let guard = CloseGuard::default();
        assert!(!guard.must_prompt(None), "no state means nothing to lose");

        let state = loaded_state().map_err(|err| err.to_string())?;
        assert!(
            !guard.must_prompt(Some(&state)),
            "a clean build closes at once"
        );

        state.update_notes("Unsaved".to_owned())?;
        assert!(guard.must_prompt(Some(&state)));

        guard.open_prompt().ok_or("prompt open")?.close(true);
        assert!(
            !guard.must_prompt(Some(&state)),
            "the confirmed exit does not prompt again"
        );
        Ok(())
    }

    #[test]
    fn opens_one_prompt_at_a_time() -> Result<(), String> {
        let guard = CloseGuard::default();
        let lease = guard.open_prompt().ok_or("first prompt")?;
        assert!(
            guard.open_prompt().is_none(),
            "a second request while open shows no prompt"
        );

        lease.close(false);
        assert!(!guard.flags.prompt_open.load(Ordering::SeqCst));
        let lease = guard.open_prompt().ok_or("prompt after cancel")?;
        lease.close(true);
        assert!(!guard.must_prompt(None));
        assert!(guard.flags.close_confirmed.load(Ordering::SeqCst));
        assert!(!guard.flags.prompt_open.load(Ordering::SeqCst));
        Ok(())
    }

    #[test]
    fn dropping_an_unanswered_prompt_closes_it() -> Result<(), String> {
        let guard = CloseGuard::default();
        let lease = guard.open_prompt().ok_or("first prompt")?;
        assert!(guard.flags.prompt_open.load(Ordering::SeqCst));

        drop(lease);
        assert!(!guard.flags.prompt_open.load(Ordering::SeqCst));
        assert!(
            !guard.flags.close_confirmed.load(Ordering::SeqCst),
            "a dropped prompt does not close the app"
        );
        assert!(
            guard.open_prompt().is_some(),
            "the next request prompts again"
        );
        Ok(())
    }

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
