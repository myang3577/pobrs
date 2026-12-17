//! Hairline controls that use the application [`crate::Theme`].

mod button;
mod checkbox;
mod label;
mod number_field;
mod scroll;
mod section_header;
mod tabs;
mod text_input;
mod tooltip;

use gpui::{App, BoxShadow, ClickEvent, KeyBinding, StyleRefinement, Styled, Window, actions, px};

use crate::Theme;

pub use button::Button;
pub use checkbox::Checkbox;
pub use label::Label;
pub use number_field::{NumberField, NumberFieldEvent};
pub use scroll::{scroll_x, scroll_y};
pub use section_header::SectionHeader;
pub use tabs::{Tab, Tabs};
pub use text_input::{TextInput, TextInputEvent};
pub use tooltip::Tooltip;

actions!(
    rubigo,
    [
        /// Move focus to the next tab stop. [`crate::init`] binds Tab. A [`TextInput`] handles
        /// it; add a handler that calls `Window::focus_next` to the root view for other controls.
        FocusNext,
        /// Move focus to the previous tab stop. [`crate::init`] binds Shift-Tab.
        FocusPrevious,
    ]
);

type Listener<E> = Box<dyn Fn(&E, &mut Window, &mut App)>;
type ClickListener = Listener<ClickEvent>;

pub(crate) fn bind_keys(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new("tab", FocusNext, None),
        KeyBinding::new("shift-tab", FocusPrevious, None),
    ]);
    text_input::bind_keys(cx);
    number_field::bind_keys(cx);
}

fn focus_ring(style: StyleRefinement, theme: &Theme) -> StyleRefinement {
    style.shadow(vec![
        BoxShadow::new(px(0.), px(0.), theme.colors.accent)
            .spread_radius(theme.border.focus_width)
            .inset(),
    ])
}
