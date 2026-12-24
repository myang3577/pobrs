//! The keys and the commands of the Gear page. The shell adds [`ITEMS_TAB_CONTEXT`] while the page
//! shows, and sends the actions here, so they work wherever the focus is, except in text controls.

use gpui::{App, KeyBinding, actions};

/// Key context that the shell root has while the Gear page shows.
pub const ITEMS_TAB_CONTEXT: &str = "ItemsTab";

/// The Gear page outside text controls.
const ITEMS_KEYS: &str = "ItemsTab && !TextControl";

actions!(
    items,
    [
        /// Edit the hovered item slot (`E`).
        OpenHoveredItem,
        /// Search the trade site for the slots of the build.
        TradeForItems,
        /// Search the trade site for the selected item slot.
        TradeForSlot,
        /// Craft an item from a base.
        CraftItem,
        /// Create an item from its text.
        CreateItem,
        /// Make, rename, and delete gear sets.
        ManageGearSets,
        /// Sort the items of the build by their slot.
        SortItems,
        /// Delete the items that no gear set and no passive tree uses.
        DeleteUnusedItems,
        /// Delete every item of the build.
        DeleteAllItems,
        /// Save the open item to the build.
        SaveItem,
        /// Close the open item and drop its changes.
        CancelItemEdit,
        /// Edit the text of the open item.
        EditItemText,
    ]
);

/// Binds the keys of the Gear page.
pub fn bind_keys(cx: &mut App) {
    cx.bind_keys([KeyBinding::new("e", OpenHoveredItem, Some(ITEMS_KEYS))]);
}
