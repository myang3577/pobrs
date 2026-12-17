//! Hairline controls that use the application [`crate::Theme`].

mod button;
mod checkbox;
mod label;
mod list;
mod menu;
mod modal;
mod number_field;
mod scroll;
mod section_header;
mod select;
mod tabs;
mod text_input;
mod tooltip;

use std::{cell::Cell, rc::Rc};

use gpui::{
    App, Bounds, BoxShadow, ClickEvent, Div, IntoElement, KeyBinding, Pixels, Stateful,
    StyleRefinement, Styled, Window, actions, canvas, prelude::*, px,
};

use crate::Theme;

pub use button::Button;
pub use checkbox::Checkbox;
pub use label::Label;
pub use list::{List, ListEvent, ListRowState};
pub use menu::{ContextMenu, Menu, MenuAction, MenuItem};
pub use modal::Modal;
pub use number_field::{NumberField, NumberFieldEvent};
pub use scroll::{ScrollAxis, Scrollbar, ScrollbarHandle, scroll_x, scroll_y};
pub use section_header::SectionHeader;
pub use select::{Select, SelectEntry, SelectEvent, SelectOption, SelectPlacement};
pub use tabs::{Tab, Tabs};
pub use text_input::{TextInput, TextInputEvent};
pub use tooltip::Tooltip;

pub(super) const MODAL_LAYER_PRIORITY: usize = 10;
pub(super) const POPOVER_LAYER_PRIORITY: usize = 20;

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
    list::bind_keys(cx);
    menu::bind_keys(cx);
    select::bind_keys(cx);
    modal::bind_keys(cx);
}

fn focus_ring(style: StyleRefinement, theme: &Theme) -> StyleRefinement {
    style.shadow(vec![
        BoxShadow::new(px(0.), px(0.), theme.colors.accent)
            .spread_radius(theme.border.focus_width)
            .inset(),
    ])
}

/// Apply the Hairline overlay surface (background, strong border, radius, and body typography).
pub(super) fn style_overlay_surface(element: Stateful<Div>, theme: &Theme) -> Stateful<Div> {
    element
        .bg(theme.colors.surface)
        .border(theme.border.width)
        .border_color(theme.colors.border_strong)
        .rounded(theme.border.radius)
        .font_family(theme.text.family.clone())
        .text_size(theme.text.size)
}

/// Attach `FocusNext` and `FocusPrevious` action handlers to a focusable control element.
pub(super) fn handle_tab_focus(element: Stateful<Div>) -> Stateful<Div> {
    element
        .on_action(|_: &FocusNext, window, cx| window.focus_next(cx))
        .on_action(|_: &FocusPrevious, window, cx| window.focus_prev(cx))
}

/// Invisible full-size canvas that records its parent's laid-out bounds during prepaint.
pub(super) fn track_bounds(target: Rc<Cell<Bounds<Pixels>>>) -> impl IntoElement {
    canvas(move |bounds, _, _| target.set(bounds), |_, (), _, _| {})
        .absolute()
        .inset_0()
}
