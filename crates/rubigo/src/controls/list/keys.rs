use gpui::{App, KeyBinding, actions};

actions!(
    list,
    [
        /// Move selection to the previous enabled row.
        SelectPrevious,
        /// Move selection to the next enabled row.
        SelectNext,
        /// Move selection to the first enabled row.
        SelectFirst,
        /// Move selection to the last enabled row.
        SelectLast,
        /// Move selection up by one viewport page.
        PageUp,
        /// Move selection down by one viewport page.
        PageDown,
        /// Activate the currently selected row.
        Activate,
    ]
);

/// Key context of a focused [`super::List`].
pub(super) const CONTEXT: &str = "List";

pub(in crate::controls) fn bind_keys(cx: &mut App) {
    let context = Some(CONTEXT);
    cx.bind_keys([
        KeyBinding::new("up", SelectPrevious, context),
        KeyBinding::new("down", SelectNext, context),
        KeyBinding::new("home", SelectFirst, context),
        KeyBinding::new("end", SelectLast, context),
        KeyBinding::new("pageup", PageUp, context),
        KeyBinding::new("pagedown", PageDown, context),
        KeyBinding::new("enter", Activate, context),
    ]);
}
