//! The shortcuts of the Items tab. The shell adds [`ITEMS_TAB_CONTEXT`] while the tab shows, so
//! they work wherever the focus is, except in text controls.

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
        /// Copy the hovered item, else the display item, to the clipboard.
        CopyItem,
        /// Show the item text of the clipboard as the display item.
        PasteItem,
        /// Focus the search field of the item database.
        FindInDatabase,
        /// Show or hide the stat changes of the item previews.
        ToggleItemDiffs,
    ]
);

/// Binds the keys of the Items tab.
pub fn bind_keys(cx: &mut App) {
    let items = Some(ITEMS_KEYS);
    cx.bind_keys([
        KeyBinding::new("e", OpenHoveredItem, items),
        KeyBinding::new("ctrl-c", CopyItem, items),
        KeyBinding::new("ctrl-v", PasteItem, items),
        KeyBinding::new("ctrl-f", FindInDatabase, Some(ITEMS_TAB_CONTEXT)),
        KeyBinding::new("ctrl-d", ToggleItemDiffs, items),
    ]);
    if cfg!(target_os = "macos") {
        cx.bind_keys([
            KeyBinding::new("cmd-c", CopyItem, items),
            KeyBinding::new("cmd-v", PasteItem, items),
            KeyBinding::new("cmd-f", FindInDatabase, Some(ITEMS_TAB_CONTEXT)),
            KeyBinding::new("cmd-d", ToggleItemDiffs, items),
        ]);
    }
}
