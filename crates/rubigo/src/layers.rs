//! Paint layers of deferred draws, for `gpui::deferred(..).with_priority(..)`.
//!
//! gpui paints deferred draws after the rest of the window, in the order of their priority. A draw
//! with a higher priority paints over a draw with a lower priority and gets the pointer first.
//! Draws with the same priority paint in the order of the element tree. A layer has
//! [`LAYER_SIZE`] priorities: stack the items of one layer as `layer + n`, with `n` less than
//! [`LAYER_SIZE`].
//!
//! From the bottom to the top: [`MODAL`], [`FLOATING_PANEL`], [`POPOVER`], [`MENU`], [`TOOLTIP`].

/// Number of priorities in each layer.
pub const LAYER_SIZE: usize = 100;

/// Modal dialogs and their backdrop, over the page.
pub const MODAL: usize = 100;

/// Panels that the user moves over the page, such as a part of a page popped out into its own
/// panel. They stay over modal dialogs, and the popovers of the page stay over them.
pub const FLOATING_PANEL: usize = MODAL + LAYER_SIZE;

/// Popovers attached to a control, such as the list of a select or a details popup.
pub const POPOVER: usize = FLOATING_PANEL + LAYER_SIZE;

/// Menus, including context menus.
pub const MENU: usize = POPOVER + LAYER_SIZE;

/// Tooltips that show while the pointer is on an element.
pub const TOOLTIP: usize = MENU + LAYER_SIZE;
