//! The accessible role and state of a custom button that toggles, such as a pinned stat row, a
//! game switch, or a sort column.

use gpui::{Role, StatefulInteractiveElement, accesskit::Toggled};

/// Marks a custom element as a toggle button.
pub trait ToggleButton: StatefulInteractiveElement + Sized {
    /// Gives the element the button role and the pressed state `pressed`.
    #[must_use]
    fn toggle_button(self, pressed: bool) -> Self {
        self.role(Role::Button).aria_toggled(Toggled::from(pressed))
    }
}

impl<E: StatefulInteractiveElement> ToggleButton for E {}
