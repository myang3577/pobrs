//! Native confirmation guard when closing a window or quitting with unsaved build changes.

use std::sync::atomic::{AtomicBool, Ordering};

use tauri::{AppHandle, Manager, RunEvent, Window, WindowEvent};
use tauri_plugin_dialog::{DialogExt, MessageDialogButtons, MessageDialogKind};

use crate::DesktopState;

/// Menu item ID of the guarded Quit item that replaces the default macOS Quit item.
const QUIT_MENU_ID: &str = "guarded-quit";

/// Records that the user chose to discard unsaved changes, so the close or exit that follows
/// does not prompt again, and whether the discard prompt is open.
#[derive(Debug, Default)]
pub(crate) struct CloseGuard {
    discard_confirmed: AtomicBool,
    prompt_open: AtomicBool,
}

impl CloseGuard {
    fn confirm_discard(&self) {
        self.discard_confirmed.store(true, Ordering::SeqCst);
    }

    /// Marks the discard prompt open. Returns `false` when it is already open, so a second close
    /// or quit request does not show a second prompt.
    fn open_prompt(&self) -> bool {
        self.prompt_open
            .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
            .is_ok()
    }

    /// Records the answer of the open discard prompt.
    fn close_prompt(&self, confirmed: bool) {
        if confirmed {
            self.confirm_discard();
        }
        self.prompt_open.store(false, Ordering::SeqCst);
    }

    /// Returns whether closing or quitting must ask the user first.
    pub(crate) fn must_prompt(&self, state: Option<&DesktopState>) -> bool {
        !self.discard_confirmed.load(Ordering::SeqCst) && state.is_some_and(DesktopState::is_dirty)
    }
}

/// Returns whether closing or quitting the app must ask the user first.
fn must_prompt(app: &AppHandle) -> bool {
    let state = app.try_state::<DesktopState>();
    app.try_state::<CloseGuard>()
        .is_some_and(|guard| guard.must_prompt(state.as_deref()))
}

/// Asks the user to discard unsaved changes. `on_discard` runs only when they confirm. Nothing
/// happens while the prompt is already open.
fn prompt_discard(app: &AppHandle, on_discard: impl FnOnce(&AppHandle) + Send + 'static) {
    if !app
        .try_state::<CloseGuard>()
        .is_some_and(|guard| guard.open_prompt())
    {
        return;
    }
    let handle = app.clone();
    let mut dialog = app
        .dialog()
        .message("Discard unsaved changes?")
        .title("Unsaved Changes")
        .kind(MessageDialogKind::Warning)
        .buttons(MessageDialogButtons::OkCancelCustom(
            "Discard".to_owned(),
            "Cancel".to_owned(),
        ));
    if let Some(window) = app.webview_windows().into_values().next() {
        dialog = dialog.parent(&window);
    }
    dialog.show(move |confirmed| {
        if let Some(guard) = handle.try_state::<CloseGuard>() {
            guard.close_prompt(confirmed);
        }
        if confirmed {
            on_discard(&handle);
        }
    });
}

/// Quits the app, first asking to discard unsaved changes when the build is dirty.
fn request_exit(app: &AppHandle) {
    if must_prompt(app) {
        prompt_discard(app, |handle| handle.exit(0));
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
    prompt_discard(window.app_handle(), move |_| {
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
        prompt_discard(app, |handle| handle.exit(0));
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

#[cfg(test)]
mod tests {
    use super::CloseGuard;
    use crate::tests::loaded_state;

    #[test]
    fn prompts_only_for_a_dirty_build_until_discard_is_confirmed() -> Result<(), String> {
        let guard = CloseGuard::default();
        assert!(!guard.must_prompt(None), "no state means nothing to lose");

        let state = loaded_state().map_err(|err| err.to_string())?;
        assert!(
            !guard.must_prompt(Some(&state)),
            "a clean build closes at once"
        );

        state.update_notes("Unsaved".to_owned())?;
        assert!(guard.must_prompt(Some(&state)));

        guard.confirm_discard();
        assert!(
            !guard.must_prompt(Some(&state)),
            "the confirmed exit does not prompt again"
        );
        Ok(())
    }

    #[test]
    fn opens_one_discard_prompt_at_a_time() {
        let guard = CloseGuard::default();
        assert!(guard.open_prompt());
        assert!(
            !guard.open_prompt(),
            "a second request while open shows no prompt"
        );

        guard.close_prompt(false);
        assert!(
            guard.open_prompt(),
            "cancel lets the next request prompt again"
        );
        guard.close_prompt(true);
        assert!(!guard.must_prompt(None));
        assert!(
            guard
                .discard_confirmed
                .load(std::sync::atomic::Ordering::SeqCst)
        );
    }
}
