//! The line under a lined text field, shared by [`super::TextInput`] and lined
//! [`super::TextArea`]s.

use gpui::{BoxShadow, px};

use crate::Theme;

/// The state of a lined field that its line shows.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum LineState {
    Normal,
    Hovered,
    Focused,
    Disabled,
    /// Invalid without focus: a danger ring around the field.
    Invalid,
    /// Invalid with focus: a thick danger line.
    InvalidFocused,
}

impl LineState {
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

/// The line under the field, or a danger ring around an invalid field without focus.
pub(super) fn field_line(theme: &Theme, state: LineState) -> Vec<BoxShadow> {
    let line = theme.controls.input.border;
    let (color, width) = match state {
        LineState::Invalid => {
            return vec![
                BoxShadow::new(px(0.), px(0.), theme.colors.danger)
                    .spread_radius(theme.border.width)
                    .inset(),
            ];
        }
        LineState::InvalidFocused => (theme.colors.danger, theme.border.selection_width),
        LineState::Focused => (line.active, theme.border.selection_width),
        LineState::Disabled => (line.disabled, theme.border.width),
        LineState::Hovered => (line.hover, theme.border.width),
        LineState::Normal => (line.normal, theme.border.width),
    };
    vec![BoxShadow::new(px(0.), -width, color).inset()]
}
