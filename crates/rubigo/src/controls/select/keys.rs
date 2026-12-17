use gpui::{App, KeyBinding, actions};

actions!(
    select,
    [
        /// Open the drop-down popover.
        Open,
        /// Highlight the previous enabled option.
        Previous,
        /// Highlight the next enabled option.
        Next,
        /// Highlight the first enabled option.
        First,
        /// Highlight the last enabled option.
        Last,
        /// Move the highlight up by one popover page.
        PageUp,
        /// Move the highlight down by one popover page.
        PageDown,
        /// Choose the highlighted option and close the popover.
        Confirm,
        /// Close the popover without changing the selection.
        Close,
    ]
);

/// Key context of a focused closed [`super::Select`] trigger.
pub(super) const TRIGGER_CONTEXT: &str = "Select";

/// Key context of an open [`super::Select`] popover.
pub(super) const POPUP_CONTEXT: &str = "SelectPopup";

/// Key context of an open [`super::Select`] popover with a filter field. Space types into the
/// field there instead of choosing the highlighted option.
pub(super) const FILTER_POPUP_CONTEXT: &str = "SelectPopup filter";

pub(in crate::controls) fn bind_keys(cx: &mut App) {
    let trigger = Some(TRIGGER_CONTEXT);
    let popup = Some(POPUP_CONTEXT);
    cx.bind_keys([
        KeyBinding::new("enter", Open, trigger),
        KeyBinding::new("space", Open, trigger),
        KeyBinding::new("down", Open, trigger),
        KeyBinding::new("up", Open, trigger),
        KeyBinding::new("up", Previous, popup),
        KeyBinding::new("down", Next, popup),
        KeyBinding::new("home", First, popup),
        KeyBinding::new("end", Last, popup),
        KeyBinding::new("pageup", PageUp, popup),
        KeyBinding::new("pagedown", PageDown, popup),
        KeyBinding::new("enter", Confirm, popup),
        KeyBinding::new("space", Confirm, Some("SelectPopup && !filter")),
        KeyBinding::new("escape", Close, popup),
    ]);
}
