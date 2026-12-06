//! Native confirmation guard when closing a window or quitting with unsaved build changes.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use tauri::{AppHandle, Manager, RunEvent, Window, WindowEvent};
use tauri_plugin_dialog::{DialogExt, MessageDialogButtons, MessageDialogKind};

use crate::DesktopState;

/// Menu item ID of the guarded Quit item that replaces the default macOS Quit item.
const QUIT_MENU_ID: &str = "guarded-quit";

#[derive(Debug, Default)]
struct GuardFlags {
    discard_confirmed: AtomicBool,
    prompt_open: AtomicBool,
}

/// Records that the user chose to discard unsaved changes, so the close or exit that follows
/// does not prompt again, and whether the discard prompt is open.
#[derive(Debug, Default)]
pub(crate) struct CloseGuard {
    flags: Arc<GuardFlags>,
}

/// The open discard prompt. Dropping it closes the prompt, so a dialog that drops its callback
/// without a call does not block closing and quitting for good.
#[derive(Debug)]
struct PromptLease {
    flags: Arc<GuardFlags>,
}

impl PromptLease {
    /// Records the answer of the prompt and closes it.
    fn close(self, confirmed: bool) {
        if confirmed {
            self.flags.discard_confirmed.store(true, Ordering::SeqCst);
        }
    }
}

impl Drop for PromptLease {
    fn drop(&mut self) {
        self.flags.prompt_open.store(false, Ordering::SeqCst);
    }
}

impl CloseGuard {
    /// Marks the discard prompt open. Returns `None` when it is already open, so a second close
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
        !self.flags.discard_confirmed.load(Ordering::SeqCst)
            && state.is_some_and(DesktopState::is_dirty)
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
    let Some(lease) = app
        .try_state::<CloseGuard>()
        .and_then(|guard| guard.open_prompt())
    else {
        return;
    };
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
        lease.close(confirmed);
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
    use std::sync::atomic::Ordering;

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

        guard.open_prompt().ok_or("prompt open")?.close(true);
        assert!(
            !guard.must_prompt(Some(&state)),
            "the confirmed exit does not prompt again"
        );
        Ok(())
    }

    #[test]
    fn opens_one_discard_prompt_at_a_time() -> Result<(), String> {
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
        assert!(guard.flags.discard_confirmed.load(Ordering::SeqCst));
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
            !guard.flags.discard_confirmed.load(Ordering::SeqCst),
            "a dropped prompt does not discard"
        );
        assert!(
            guard.open_prompt().is_some(),
            "the next request prompts again"
        );
        Ok(())
    }
}
