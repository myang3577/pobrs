//! Shared and control-specific actions and platform key bindings for text controls.

use gpui::{App, KeyBinding, actions};

actions!(
    text_control,
    [
        /// Delete the selection or the character before the caret.
        Backspace,
        /// Delete the selection or the character after the caret.
        Delete,
        /// Delete to the start of the previous word.
        DeleteWordLeft,
        /// Delete to the end of the next word.
        DeleteWordRight,
        /// Delete from the caret to the start of the current visual line.
        DeleteToLineStart,
        /// Delete from the caret to the end of the current paragraph, or the line break at its end.
        DeleteToParagraphEnd,
        /// Move the caret one character left.
        Left,
        /// Move the caret one character right.
        Right,
        /// Move the caret one visual line up.
        Up,
        /// Move the caret one visual line down.
        Down,
        /// Move the caret to the start of the previous word.
        WordLeft,
        /// Move the caret to the end of the next word.
        WordRight,
        /// Extend the selection one character left.
        SelectLeft,
        /// Extend the selection one character right.
        SelectRight,
        /// Extend the selection one visual line up.
        SelectUp,
        /// Extend the selection one visual line down.
        SelectDown,
        /// Extend the selection to the start of the previous word.
        SelectWordLeft,
        /// Extend the selection to the end of the next word.
        SelectWordRight,
        /// Move the caret to the start of the current line.
        Home,
        /// Move the caret to the end of the current line.
        End,
        /// Extend the selection to the start of the current line.
        SelectToHome,
        /// Extend the selection to the end of the current line.
        SelectToEnd,
        /// Move the caret to the start of the document.
        DocumentStart,
        /// Move the caret to the end of the document.
        DocumentEnd,
        /// Extend the selection to the start of the document.
        SelectToDocumentStart,
        /// Extend the selection to the end of the document.
        SelectToDocumentEnd,
        /// Move the caret up by one viewport page.
        PageUp,
        /// Move the caret down by one viewport page.
        PageDown,
        /// Extend the selection up by one viewport page.
        SelectPageUp,
        /// Extend the selection down by one viewport page.
        SelectPageDown,
        /// Select all text.
        SelectAll,
        /// Copy the selection to the clipboard.
        Copy,
        /// Move the selection to the clipboard.
        Cut,
        /// Replace the selection with the clipboard text.
        Paste,
        /// Undo the last edit group.
        Undo,
        /// Re-apply the last undone edit group.
        Redo,
        /// Submit a single-line input, or a text area that submits on Enter.
        Submit,
        /// Cancel a single-line input.
        Cancel,
        /// Insert a line break in a multi-line text area.
        Newline,
        /// Open the system character palette.
        ShowCharacterPalette,
    ]
);

/// Key context shared by [`super::TextInput`] and [`super::TextArea`].
pub(super) const SHARED_CONTEXT: &str = "TextControl";
/// Key context of a focused [`super::TextInput`].
pub(super) const INPUT_CONTEXT: &str = "TextControl TextInput";
/// Key context of a focused [`super::TextArea`].
pub(super) const AREA_CONTEXT: &str = "TextControl TextArea";

pub(in crate::controls) fn bind_keys(cx: &mut App) {
    bind_shared_keys(cx);
    bind_input_keys(cx);
    bind_area_keys(cx);
}

fn bind_shared_keys(cx: &mut App) {
    let shared = Some(SHARED_CONTEXT);
    cx.bind_keys([
        KeyBinding::new("backspace", Backspace, shared),
        KeyBinding::new("shift-backspace", Backspace, shared),
        KeyBinding::new("delete", Delete, shared),
        KeyBinding::new("left", Left, shared),
        KeyBinding::new("right", Right, shared),
        KeyBinding::new("shift-left", SelectLeft, shared),
        KeyBinding::new("shift-right", SelectRight, shared),
        KeyBinding::new("home", Home, shared),
        KeyBinding::new("end", End, shared),
        KeyBinding::new("shift-home", SelectToHome, shared),
        KeyBinding::new("shift-end", SelectToEnd, shared),
    ]);
    if cfg!(target_os = "macos") {
        cx.bind_keys([
            KeyBinding::new("alt-backspace", DeleteWordLeft, shared),
            KeyBinding::new("alt-delete", DeleteWordRight, shared),
            KeyBinding::new("alt-left", WordLeft, shared),
            KeyBinding::new("alt-right", WordRight, shared),
            KeyBinding::new("alt-shift-left", SelectWordLeft, shared),
            KeyBinding::new("alt-shift-right", SelectWordRight, shared),
            KeyBinding::new("cmd-left", Home, shared),
            KeyBinding::new("cmd-right", End, shared),
            KeyBinding::new("cmd-shift-left", SelectToHome, shared),
            KeyBinding::new("cmd-shift-right", SelectToEnd, shared),
            KeyBinding::new("cmd-a", SelectAll, shared),
            KeyBinding::new("cmd-c", Copy, shared),
            KeyBinding::new("cmd-x", Cut, shared),
            KeyBinding::new("cmd-v", Paste, shared),
            KeyBinding::new("cmd-z", Undo, shared),
            KeyBinding::new("cmd-shift-z", Redo, shared),
            KeyBinding::new("ctrl-cmd-space", ShowCharacterPalette, shared),
            // The Emacs keys of the macOS text system.
            KeyBinding::new("ctrl-a", Home, shared),
            KeyBinding::new("ctrl-e", End, shared),
            KeyBinding::new("ctrl-f", Right, shared),
            KeyBinding::new("ctrl-b", Left, shared),
            KeyBinding::new("ctrl-k", DeleteToParagraphEnd, shared),
        ]);
    } else {
        cx.bind_keys([
            KeyBinding::new("ctrl-backspace", DeleteWordLeft, shared),
            KeyBinding::new("ctrl-delete", DeleteWordRight, shared),
            KeyBinding::new("ctrl-left", WordLeft, shared),
            KeyBinding::new("ctrl-right", WordRight, shared),
            KeyBinding::new("ctrl-shift-left", SelectWordLeft, shared),
            KeyBinding::new("ctrl-shift-right", SelectWordRight, shared),
            KeyBinding::new("ctrl-a", SelectAll, shared),
            KeyBinding::new("ctrl-c", Copy, shared),
            KeyBinding::new("ctrl-x", Cut, shared),
            KeyBinding::new("ctrl-v", Paste, shared),
            KeyBinding::new("ctrl-z", Undo, shared),
            KeyBinding::new("ctrl-shift-z", Redo, shared),
            KeyBinding::new("ctrl-y", Redo, shared),
        ]);
    }
}

fn bind_input_keys(cx: &mut App) {
    let input = Some("TextInput");
    cx.bind_keys([
        KeyBinding::new("enter", Submit, input),
        KeyBinding::new("escape", Cancel, input),
    ]);
}

fn bind_area_keys(cx: &mut App) {
    let area = Some("TextArea");
    cx.bind_keys([
        KeyBinding::new("enter", Submit, area),
        KeyBinding::new("shift-enter", Newline, area),
        KeyBinding::new("up", Up, area),
        KeyBinding::new("down", Down, area),
        KeyBinding::new("shift-up", SelectUp, area),
        KeyBinding::new("shift-down", SelectDown, area),
        KeyBinding::new("pageup", PageUp, area),
        KeyBinding::new("pagedown", PageDown, area),
        KeyBinding::new("shift-pageup", SelectPageUp, area),
        KeyBinding::new("shift-pagedown", SelectPageDown, area),
    ]);
    if cfg!(target_os = "macos") {
        cx.bind_keys([
            KeyBinding::new("cmd-backspace", DeleteToLineStart, area),
            KeyBinding::new("cmd-up", DocumentStart, area),
            KeyBinding::new("cmd-down", DocumentEnd, area),
            KeyBinding::new("cmd-shift-up", SelectToDocumentStart, area),
            KeyBinding::new("cmd-shift-down", SelectToDocumentEnd, area),
            KeyBinding::new("ctrl-p", Up, area),
            KeyBinding::new("ctrl-n", Down, area),
        ]);
    } else {
        cx.bind_keys([
            KeyBinding::new("ctrl-home", DocumentStart, area),
            KeyBinding::new("ctrl-end", DocumentEnd, area),
            KeyBinding::new("ctrl-shift-home", SelectToDocumentStart, area),
            KeyBinding::new("ctrl-shift-end", SelectToDocumentEnd, area),
        ]);
    }
}
