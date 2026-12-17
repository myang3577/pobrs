use gpui::{App, KeyBinding, actions};

actions!(
    text_input,
    [
        /// Delete the selection or the character before the caret.
        Backspace,
        /// Delete the selection or the character after the caret.
        Delete,
        /// Delete to the start of the previous word.
        DeleteWordLeft,
        /// Delete to the end of the next word.
        DeleteWordRight,
        /// Move the caret one character left.
        Left,
        /// Move the caret one character right.
        Right,
        /// Move the caret to the start of the previous word.
        WordLeft,
        /// Move the caret to the end of the next word.
        WordRight,
        /// Extend the selection one character left.
        SelectLeft,
        /// Extend the selection one character right.
        SelectRight,
        /// Extend the selection to the start of the previous word.
        SelectWordLeft,
        /// Extend the selection to the end of the next word.
        SelectWordRight,
        /// Move the caret to the start of the text.
        Home,
        /// Move the caret to the end of the text.
        End,
        /// Extend the selection to the start of the text.
        SelectToHome,
        /// Extend the selection to the end of the text.
        SelectToEnd,
        /// Select all text.
        SelectAll,
        /// Copy the selection to the clipboard.
        Copy,
        /// Move the selection to the clipboard.
        Cut,
        /// Replace the selection with the clipboard text.
        Paste,
        /// Restore the text before the last edit.
        Undo,
        /// Apply the last undone edit again.
        Redo,
        /// Send a submit event.
        Submit,
        /// Send a cancel event.
        Cancel,
        /// Open the system character palette.
        ShowCharacterPalette,
    ]
);

/// The key context of a focused [`super::TextInput`].
pub(super) const CONTEXT: &str = "TextInput";

pub(in crate::controls) fn bind_keys(cx: &mut App) {
    let context = Some(CONTEXT);
    cx.bind_keys([
        KeyBinding::new("backspace", Backspace, context),
        KeyBinding::new("shift-backspace", Backspace, context),
        KeyBinding::new("delete", Delete, context),
        KeyBinding::new("left", Left, context),
        KeyBinding::new("right", Right, context),
        KeyBinding::new("shift-left", SelectLeft, context),
        KeyBinding::new("shift-right", SelectRight, context),
        KeyBinding::new("home", Home, context),
        KeyBinding::new("end", End, context),
        KeyBinding::new("shift-home", SelectToHome, context),
        KeyBinding::new("shift-end", SelectToEnd, context),
        KeyBinding::new("enter", Submit, context),
        KeyBinding::new("escape", Cancel, context),
    ]);
    if cfg!(target_os = "macos") {
        cx.bind_keys([
            KeyBinding::new("alt-backspace", DeleteWordLeft, context),
            KeyBinding::new("alt-delete", DeleteWordRight, context),
            KeyBinding::new("alt-left", WordLeft, context),
            KeyBinding::new("alt-right", WordRight, context),
            KeyBinding::new("alt-shift-left", SelectWordLeft, context),
            KeyBinding::new("alt-shift-right", SelectWordRight, context),
            KeyBinding::new("cmd-left", Home, context),
            KeyBinding::new("cmd-right", End, context),
            KeyBinding::new("cmd-shift-left", SelectToHome, context),
            KeyBinding::new("cmd-shift-right", SelectToEnd, context),
            KeyBinding::new("cmd-a", SelectAll, context),
            KeyBinding::new("cmd-c", Copy, context),
            KeyBinding::new("cmd-x", Cut, context),
            KeyBinding::new("cmd-v", Paste, context),
            KeyBinding::new("cmd-z", Undo, context),
            KeyBinding::new("cmd-shift-z", Redo, context),
            KeyBinding::new("ctrl-cmd-space", ShowCharacterPalette, context),
        ]);
    } else {
        cx.bind_keys([
            KeyBinding::new("ctrl-backspace", DeleteWordLeft, context),
            KeyBinding::new("ctrl-delete", DeleteWordRight, context),
            KeyBinding::new("ctrl-left", WordLeft, context),
            KeyBinding::new("ctrl-right", WordRight, context),
            KeyBinding::new("ctrl-shift-left", SelectWordLeft, context),
            KeyBinding::new("ctrl-shift-right", SelectWordRight, context),
            KeyBinding::new("ctrl-a", SelectAll, context),
            KeyBinding::new("ctrl-c", Copy, context),
            KeyBinding::new("ctrl-x", Cut, context),
            KeyBinding::new("ctrl-v", Paste, context),
            KeyBinding::new("ctrl-z", Undo, context),
            KeyBinding::new("ctrl-shift-z", Redo, context),
            KeyBinding::new("ctrl-y", Redo, context),
        ]);
    }
}
