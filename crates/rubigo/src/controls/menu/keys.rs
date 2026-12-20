use gpui::{App, KeyBinding, actions};

actions!(
    menu,
    [
        /// Highlight the previous enabled item in the menu.
        Previous,
        /// Highlight the next enabled item in the menu.
        Next,
        /// Highlight the first enabled item in the menu.
        First,
        /// Highlight the last enabled item in the menu.
        Last,
        /// Activate the highlighted menu item.
        Confirm,
        /// Close the menu without running an item.
        Dismiss,
    ]
);

actions!(
    menu,
    [
        /// Open the context menu of the focused element (`Shift+F10` or the Menu key).
        OpenContextMenu,
    ]
);

/// Key context of an open menu popup.
pub(super) const CONTEXT: &str = "Menu";

pub(in crate::controls) fn bind_keys(cx: &mut App) {
    let context = Some(CONTEXT);
    cx.bind_keys([
        KeyBinding::new("up", Previous, context),
        KeyBinding::new("down", Next, context),
        KeyBinding::new("home", First, context),
        KeyBinding::new("end", Last, context),
        KeyBinding::new("enter", Confirm, context),
        KeyBinding::new("space", Confirm, context),
        KeyBinding::new("escape", Dismiss, context),
        KeyBinding::new("shift-f10", OpenContextMenu, None),
        KeyBinding::new("menu", OpenContextMenu, None),
    ]);
}
