//! The `E` key of the Items tab. The shell adds [`ITEMS_TAB_CONTEXT`] while the tab shows, so it
//! works wherever the focus is, except in text controls.

use gpui::{App, KeyBinding, actions};

/// Key context that the shell root has while the Items tab shows.
pub const ITEMS_TAB_CONTEXT: &str = "ItemsTab";

/// The Items tab outside text controls.
const ITEMS_KEYS: &str = "ItemsTab && !TextControl";

actions!(
    items,
    [
        /// Open the item of the slot under the pointer as the display item (`E`).
        OpenHoveredItem,
    ]
);

/// Binds the keys of the Items tab.
pub fn bind_keys(cx: &mut App) {
    cx.bind_keys([KeyBinding::new("e", OpenHoveredItem, Some(ITEMS_KEYS))]);
}
