//! Application actions and keyboard bindings for `pob-desktop`.

use gpui::{App, KeyBinding, Window, actions};

/// Key context attached to the desktop shell root element.
pub const SHELL_CONTEXT: &str = "DesktopShell";

/// Key context for Calcs tab shortcuts.
pub(crate) const CALCS_CONTEXT: &str = "CalcsTab";

/// Key context of the `Saved builds` dialog, where Ctrl/Cmd+N starts a new build as upstream.
pub(crate) const BUILDS_DIALOG_CONTEXT: &str = "SavedBuilds";

/// Everywhere except the `Saved builds` dialog.
const NEW_WINDOW_CONTEXT: &str = "!SavedBuilds";

/// The key context of every rubigo text control. Their keys stay text editing.
const TEXT_CONTROL_CONTEXT: &str = "TextControl";

/// The shell outside text controls, which have their own undo and their own `?`.
const NON_TEXT_CONTEXT: &str = "DesktopShell && !TextControl";

/// Whether the focus is in a rubigo text control. Key handlers of shortcuts skip these keys.
#[must_use]
pub fn in_text_control(window: &Window) -> bool {
    window
        .context_stack()
        .iter()
        .any(|context| context.contains(TEXT_CONTROL_CONTEXT))
}

actions!(
    pob_desktop,
    [
        /// Undo the last build edit.
        Undo,
        /// Redo the last undone build edit.
        Redo,
        /// Save the active build.
        Save,
        /// Quit the application. Each window with unsaved changes asks first.
        Quit,
        /// Open a new window with a new build of the game of the active window.
        NewWindow,
        /// Close the active build.
        CloseBuild,
        /// Dismiss an open sidebar breakdown popover.
        DismissPopover,
        /// Show or hide the About and keyboard shortcuts dialog.
        ToggleAbout,
        /// Open the Import/Export tab.
        OpenImport,
        /// Open workspace tab 1 (`Tree`).
        SelectTab1,
        /// Open workspace tab 2 (`Skills`).
        SelectTab2,
        /// Open workspace tab 3 (`Items`).
        SelectTab3,
        /// Open workspace tab 4 (`Calcs`).
        SelectTab4,
        /// Open workspace tab 5 (`Configuration`).
        SelectTab5,
        /// Open workspace tab 6 (`Notes`).
        SelectTab6,
        /// Open workspace tab 7 (`Party`).
        SelectTab7,
        /// Open workspace tab 8 (`Agent`).
        SelectTab8,
        /// Focus the Calcs search field.
        FocusSearch,
        /// Show or hide the stat changes of the previews of the active tab.
        ToggleStatDiffs,
    ]
);

#[cfg(target_os = "macos")]
actions!(
    pob_desktop,
    [
        /// Select the next native window tab.
        ShowNextTab,
        /// Select the previous native window tab.
        ShowPreviousTab,
        /// Put all open windows in one native tab group.
        MergeAllWindows,
        /// Move the active tab to its own window.
        MoveTabToNewWindow,
        /// Toggle the native tab overview.
        ShowAllTabs,
        /// Select native window tab 1 of the tab group.
        SelectWindowTab1,
        /// Select native window tab 2 of the tab group.
        SelectWindowTab2,
        /// Select native window tab 3 of the tab group.
        SelectWindowTab3,
        /// Select native window tab 4 of the tab group.
        SelectWindowTab4,
        /// Select native window tab 5 of the tab group.
        SelectWindowTab5,
        /// Select native window tab 6 of the tab group.
        SelectWindowTab6,
        /// Select native window tab 7 of the tab group.
        SelectWindowTab7,
        /// Select native window tab 8 of the tab group.
        SelectWindowTab8,
        /// Select the last native window tab of the tab group.
        SelectLastWindowTab,
        /// Hide the app.
        Hide,
        /// Hide the other apps.
        HideOthers,
        /// Show all apps.
        ShowAll,
        /// Minimize the active window to the Dock.
        Minimize,
        /// Zoom the active window, or return it to its previous size.
        ZoomWindow,
        /// Enter or exit full screen.
        ToggleFullScreen,
        /// Close the active window. A window with unsaved changes asks first.
        CloseWindow,
    ]
);

/// Register all desktop shell keyboard bindings.
pub fn bind_keys(cx: &mut App) {
    crate::tabs::tree::bind_keys(cx);
    crate::tabs::config::bind_keys(cx);
    crate::tabs::compare::config::bind_keys(cx);
    crate::tabs::notes::bind_keys(cx);
    crate::tabs::skills::bind_keys(cx);
    crate::tabs::items::bind_keys(cx);
    let shell = Some(SHELL_CONTEXT);
    let non_text = Some(NON_TEXT_CONTEXT);

    // A menu item shows the first key of its action, so the macOS keys come first.
    if cfg!(target_os = "macos") {
        cx.bind_keys([
            KeyBinding::new("cmd-z", Undo, non_text),
            KeyBinding::new("cmd-shift-z", Redo, non_text),
            KeyBinding::new("cmd-s", Save, shell),
            KeyBinding::new("cmd-i", OpenImport, shell),
            KeyBinding::new("cmd-d", ToggleStatDiffs, non_text),
            KeyBinding::new("cmd-q", Quit, None),
            KeyBinding::new("cmd-n", NewWindow, Some(NEW_WINDOW_CONTEXT)),
            KeyBinding::new("cmd-f", FocusSearch, Some(CALCS_CONTEXT)),
        ]);
    } else {
        cx.bind_keys([
            KeyBinding::new("ctrl-q", Quit, None),
            KeyBinding::new("ctrl-n", NewWindow, Some(NEW_WINDOW_CONTEXT)),
        ]);
    }
    #[cfg(target_os = "macos")]
    cx.bind_keys([
        KeyBinding::new("cmd-h", Hide, None),
        KeyBinding::new("alt-cmd-h", HideOthers, None),
        KeyBinding::new("cmd-m", Minimize, None),
        KeyBinding::new("ctrl-cmd-f", ToggleFullScreen, None),
        KeyBinding::new("cmd-w", CloseWindow, None),
    ]);

    cx.bind_keys([
        KeyBinding::new("ctrl-z", Undo, non_text),
        KeyBinding::new("ctrl-shift-z", Redo, non_text),
        KeyBinding::new("ctrl-y", Redo, non_text),
        KeyBinding::new("ctrl-s", Save, shell),
        KeyBinding::new("ctrl-w", CloseBuild, shell),
        KeyBinding::new("ctrl-d", ToggleStatDiffs, non_text),
        KeyBinding::new("escape", DismissPopover, shell),
        KeyBinding::new("ctrl-i", OpenImport, shell),
        KeyBinding::new("f1", ToggleAbout, shell),
        KeyBinding::new("?", ToggleAbout, non_text),
        KeyBinding::new("ctrl-1", SelectTab1, shell),
        KeyBinding::new("ctrl-2", SelectTab2, shell),
        KeyBinding::new("ctrl-3", SelectTab3, shell),
        KeyBinding::new("ctrl-4", SelectTab4, shell),
        KeyBinding::new("ctrl-5", SelectTab5, shell),
        KeyBinding::new("ctrl-6", SelectTab6, shell),
        KeyBinding::new("ctrl-7", SelectTab7, shell),
        KeyBinding::new("ctrl-8", SelectTab8, shell),
        KeyBinding::new("ctrl-f", FocusSearch, Some(CALCS_CONTEXT)),
    ]);
    crate::tabs::calcs::bind_keys(cx);

    #[cfg(target_os = "macos")]
    crate::windows::native_tabs::bind_keys(cx);
}
