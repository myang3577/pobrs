//! Application actions and keyboard bindings for `pob-desktop`.

use gpui::{App, KeyBinding, Window, actions};

/// Key context attached to the desktop shell root element.
pub const SHELL_CONTEXT: &str = "DesktopShell";

/// Key context of the `Saved builds` dialog, where Ctrl/Cmd+N starts a new build as upstream.
pub(crate) const BUILDS_DIALOG_CONTEXT: &str = "SavedBuilds";

/// Everywhere except the `Saved builds` dialog.
const NEW_WINDOW_CONTEXT: &str = "!SavedBuilds";

/// The key context of every rubigo text control. Their keys stay text editing.
const TEXT_CONTROL_CONTEXT: &str = "TextControl";

/// The shell outside text controls, which have their own undo.
const NON_TEXT_CONTEXT: &str = "DesktopShell && !TextControl";

/// The views of the shell. A dialog has its own search.
const VIEW_CONTEXT: &str = "DesktopShell && !Modal";

/// The objects of the views: text controls and dialogs have their own copy and paste.
const OBJECT_CONTEXT: &str = "DesktopShell && !TextControl && !Modal";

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
        /// Save the active build under a new name.
        SaveAs,
        /// Open the `Saved builds` list.
        OpenBuildList,
        /// Quit the application. Each window with unsaved changes asks first.
        Quit,
        /// Open a new window with a new build of the game of the active window.
        NewWindow,
        /// Close the active build.
        CloseBuild,
        /// Dismiss an open sidebar breakdown popover.
        DismissPopover,
        /// Show or hide the About dialog. The app menu has it.
        ToggleAbout,
        /// Focus the search of the active view.
        FocusSearch,
        /// Copy the hovered object, else the selected one.
        CopyObject,
        /// Paste the clipboard where it fits. A build code or link opens the Import tab with it.
        PasteObject,
        /// Check for a newer release of pobrs. The app menu has it.
        CheckForUpdates,
        /// Download the newer release that a check found.
        DownloadUpdate,
        /// Quit, with the unsaved-changes prompts, and install the downloaded release.
        RestartToUpdate,
        /// Open the releases page of pobrs on GitHub.
        OpenReleases,
        /// Turn automatic updates on or off. The app menu has it.
        ToggleAutomaticUpdates,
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
        /// Unhandled action for the disabled update progress menu item so AppKit validation keeps
        /// it disabled.
        UpdateInProgress,
    ]
);

/// Register all desktop shell keyboard bindings. "Mod" is Cmd on macOS and Ctrl elsewhere.
pub fn bind_keys(cx: &mut App) {
    crate::tabs::tree::bind_keys(cx);
    crate::tabs::config::bind_keys(cx);
    crate::tabs::notes::bind_keys(cx);
    crate::tabs::items::bind_keys(cx);
    let shell = Some(SHELL_CONTEXT);
    let non_text = Some(NON_TEXT_CONTEXT);
    let view = Some(VIEW_CONTEXT);
    let object = Some(OBJECT_CONTEXT);

    // A menu item shows the first key of its action, so the macOS keys come first.
    if cfg!(target_os = "macos") {
        cx.bind_keys([
            KeyBinding::new("cmd-z", Undo, non_text),
            KeyBinding::new("cmd-shift-z", Redo, non_text),
            KeyBinding::new("cmd-s", Save, shell),
            KeyBinding::new("cmd-shift-s", SaveAs, shell),
            KeyBinding::new("cmd-o", OpenBuildList, shell),
            KeyBinding::new("cmd-q", Quit, None),
            KeyBinding::new("cmd-n", NewWindow, Some(NEW_WINDOW_CONTEXT)),
            KeyBinding::new("cmd-f", FocusSearch, view),
            KeyBinding::new("cmd-c", CopyObject, object),
            KeyBinding::new("cmd-v", PasteObject, object),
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
        KeyBinding::new("ctrl-shift-s", SaveAs, shell),
        KeyBinding::new("ctrl-o", OpenBuildList, shell),
        KeyBinding::new("ctrl-w", CloseBuild, shell),
        KeyBinding::new("escape", DismissPopover, shell),
        KeyBinding::new("ctrl-f", FocusSearch, view),
        KeyBinding::new("ctrl-c", CopyObject, object),
        KeyBinding::new("ctrl-v", PasteObject, object),
    ]);
    crate::tabs::calcs::bind_keys(cx);

    #[cfg(target_os = "macos")]
    crate::windows::native_tabs::bind_keys(cx);
}
