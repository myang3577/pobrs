//! PoB-specific widgets shared across the desktop shell and tabs.

pub mod breakdown;
pub mod colors;
pub mod form;
pub mod gem_tooltip;
pub mod import_code;
pub mod item_card;
pub mod passive_tooltip;
pub mod slider;
pub mod stat_deltas;

use gpui::{App, Div, ElementId, ParentElement, SharedString, Styled, Window, div, px};
use rubigo::{Checkbox, Theme};

/// Renders a compact label-left checkbox row (`Label: [ ]`).
pub fn labeled_checkbox(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    checked: bool,
    on_change: impl Fn(&bool, &mut Window, &mut App) + 'static,
    theme: &Theme,
) -> Div {
    div()
        .flex()
        .items_center()
        .gap(px(5.))
        .child(
            div()
                .text_size(theme.text.compact)
                .text_color(theme.colors.text)
                .child(label.into()),
        )
        .child(
            Checkbox::new(id, "", checked)
                .text_size(theme.text.compact)
                .on_change(on_change),
        )
}
