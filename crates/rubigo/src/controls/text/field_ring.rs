//! The outline of a text field, shared by [`super::TextInput`] and the
//! [`super::TextArea`]s that look like one.

use gpui::BoxShadow;

use crate::Theme;
use crate::controls::outline;

/// The state of a field that its outline shows.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum FieldState {
    Normal,
    Hovered,
    Focused,
    Disabled,
    Invalid,
    InvalidFocused,
}

impl FieldState {
    /// The state of a field without the pointer over it.
    pub(super) const fn of(invalid: bool, focused: bool, disabled: bool) -> Self {
        match (invalid, focused) {
            (true, false) => Self::Invalid,
            (true, true) => Self::InvalidFocused,
            (false, true) => Self::Focused,
            (false, false) if disabled => Self::Disabled,
            (false, false) => Self::Normal,
        }
    }
}

/// The outline inside the edge of the field. It takes no layout space.
pub(super) fn field_ring(theme: &Theme, state: FieldState) -> Vec<BoxShadow> {
    let ring = theme.controls.input.border;
    let (color, width) = match state {
        FieldState::Invalid => (theme.colors.danger, theme.border.width),
        FieldState::InvalidFocused => (theme.colors.danger, theme.border.selection_width),
        FieldState::Focused => (ring.active, theme.border.selection_width),
        FieldState::Disabled => (ring.disabled, theme.border.width),
        FieldState::Hovered => (ring.hover, theme.border.width),
        FieldState::Normal => (ring.normal, theme.border.width),
    };
    outline(color, width)
}
