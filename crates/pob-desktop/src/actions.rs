//! Application actions and keyboard bindings for `pob-desktop`.

use gpui::{Action, App, KeyBinding, Window, actions};

use crate::rail::Page;

/// Key context attached to the desktop shell root element.
pub const SHELL_CONTEXT: &str = "DesktopShell";

/// Key context of the Builds home page, where Ctrl/Cmd+N starts a new build in this window.
pub(crate) const BUILDS_HOME_CONTEXT: &str = "BuildsHome";

/// Key context of the Atlas home page, where Ctrl/Cmd+N starts a new atlas tree in this window.
pub(crate) const ATLAS_HOME_CONTEXT: &str = "AtlasHome";

/// Everywhere except the home pages.
const NEW_WINDOW_CONTEXT: &str = "!BuildsHome && !AtlasHome";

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
        /// Save the active document with a new name.
        SaveAs,
        /// Open the active tool's home page.
        OpenBuildList,
        /// Show the page or the database entry before this one.
        GoBack,
        /// Show the page or the database entry that Back left.
        GoForward,
        /// Show only the icons of the page list on the left, or also the names.
        ToggleSidebar,
        /// Compare the stats with the build as it is now.
        PinStats,
        /// Import a build code, a link, or a file.
        ImportBuild,
        /// Copy a code or a link of the build, or save its file.
        ShareBuild,
        /// Connect an agent and see its changes.
        ConnectAgent,
        /// Quit pobrs (prompts if any window has unsaved changes).
        Quit,
        /// Open a new window with a blank build.
        NewWindow,
        /// Close the active build.
        CloseBuild,
        /// Dismiss an open sidebar breakdown popover.
        DismissPopover,
        /// Show or hide the About dialog.
        ToggleAbout,
        /// Focus the search bar in the current view.
        FocusSearch,
        /// Copy the hovered or selected item, node, or socket group.
        CopyObject,
        /// Paste from the clipboard (build codes and links open on the Builds page).
        PasteObject,
        /// Open the quick switcher to run a command or jump anywhere.
        ToggleQuickSwitcher,
        /// Make the text and the controls larger.
        MakeTextLarger,
        /// Make the text and the controls smaller.
        MakeTextSmaller,
        /// Show the text and the controls in the default size.
        ResetTextSize,
        /// Check for a newer version of pobrs.
        CheckForUpdates,
        /// Download the available update.
        DownloadUpdate,
        /// Restart pobrs to install the downloaded update.
        RestartToUpdate,
        /// Open the pobrs releases page on GitHub.
        OpenReleases,
        /// Toggle automatic update downloads.
        ToggleAutomaticUpdates,
    ]
);

/// Open the page at a position of the rail, from 0.
#[derive(Clone, Debug, PartialEq, Eq, Action)]
#[action(namespace = pob_desktop, no_json)]
pub struct SelectPage(pub usize);

#[cfg(target_os = "macos")]
actions!(
    pob_desktop,
    [
        /// Select the next native window tab.
        ShowNextTab,
        /// Select the previous native window tab.
        ShowPreviousTab,
        /// Merge all open windows into one tabbed window.
        MergeAllWindows,
        /// Move the active tab to its own window.
        MoveTabToNewWindow,
        /// Toggle the native tab overview.
        ShowAllTabs,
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
        /// Close the active window (prompts if there are unsaved changes).
        CloseWindow,
        /// Unhandled action for the disabled update progress menu item so AppKit validation keeps
        /// it disabled.
        UpdateInProgress,
    ]
);

/// Register all desktop shell keyboard bindings. "Mod" is Cmd on macOS and Ctrl elsewhere; macOS
/// has no Ctrl form of a Mod key.
pub fn bind_keys(cx: &mut App) {
    crate::tabs::tree::bind_keys(cx);
    crate::tabs::config::bind_keys(cx);
    crate::home::database::bind_keys(cx);
    crate::tabs::items::bind_keys(cx);
    crate::dialogs::quick_switcher::bind_keys(cx);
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
            KeyBinding::new("cmd-b", ToggleSidebar, shell),
            KeyBinding::new("cmd-[", GoBack, shell),
            KeyBinding::new("cmd-]", GoForward, shell),
            KeyBinding::new("cmd-q", Quit, None),
            KeyBinding::new("cmd-+", MakeTextLarger, None),
            KeyBinding::new("cmd-=", MakeTextLarger, None),
            KeyBinding::new("cmd--", MakeTextSmaller, None),
            KeyBinding::new("cmd-0", ResetTextSize, None),
            KeyBinding::new("cmd-n", NewWindow, Some(NEW_WINDOW_CONTEXT)),
            KeyBinding::new("cmd-f", FocusSearch, view),
            KeyBinding::new("cmd-c", CopyObject, object),
            KeyBinding::new("cmd-v", PasteObject, object),
            KeyBinding::new("cmd-k", ToggleQuickSwitcher, shell),
        ]);
    } else {
        cx.bind_keys([
            KeyBinding::new("ctrl-z", Undo, non_text),
            KeyBinding::new("ctrl-shift-z", Redo, non_text),
            KeyBinding::new("ctrl-y", Redo, non_text),
            KeyBinding::new("ctrl-s", Save, shell),
            KeyBinding::new("ctrl-shift-s", SaveAs, shell),
            KeyBinding::new("ctrl-o", OpenBuildList, shell),
            KeyBinding::new("ctrl-b", ToggleSidebar, shell),
            KeyBinding::new("alt-left", GoBack, shell),
            KeyBinding::new("alt-right", GoForward, shell),
            KeyBinding::new("ctrl-q", Quit, None),
            KeyBinding::new("ctrl-+", MakeTextLarger, None),
            KeyBinding::new("ctrl-=", MakeTextLarger, None),
            KeyBinding::new("ctrl--", MakeTextSmaller, None),
            KeyBinding::new("ctrl-0", ResetTextSize, None),
            KeyBinding::new("ctrl-n", NewWindow, Some(NEW_WINDOW_CONTEXT)),
            KeyBinding::new("ctrl-f", FocusSearch, view),
            KeyBinding::new("ctrl-c", CopyObject, object),
            KeyBinding::new("ctrl-v", PasteObject, object),
            KeyBinding::new("ctrl-k", ToggleQuickSwitcher, shell),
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

    cx.bind_keys(Page::all().enumerate().filter_map(|(position, page)| {
        Some(KeyBinding::new(
            page.keystroke()?,
            SelectPage(position),
            shell,
        ))
    }));

    // Close Build keeps the upstream Ctrl+W also on macOS, where Cmd+W closes the window.
    cx.bind_keys([
        KeyBinding::new("ctrl-w", CloseBuild, shell),
        KeyBinding::new("escape", DismissPopover, shell),
    ]);
    crate::tabs::calcs::bind_keys(cx);
    crate::widgets::keywords::bind_keys(cx);

    #[cfg(target_os = "macos")]
    crate::windows::native_tabs::bind_keys(cx);
}
