//! The rows and sections of the item controls, and the row of item dialogs.

use gpui::{
    App, ClickEvent, Context, Div, Entity, IntoElement, ParentElement, SharedString, Styled,
    Window, div, px,
};
use pob_session::views::DisplayItemView;
use pob_session::views::items::mod_dialogs::dialog_buttons;
use rubigo::{Button, NumberField, Select, Theme};

use super::{ItemControls, ItemControlsEvent};
use crate::tabs::items::hover::tagged;
use crate::tabs::items::select::choice;
use crate::widgets::colors;

/// The widest a drop-down of the controls grows.
pub(super) const SELECT_MAX_WIDTH: f32 = 384.;
/// Width of a number box of the controls.
pub(super) const NUMBER_WIDTH: f32 = 48.;
/// Width of a slider of the controls, as a native range control.
pub(super) const SLIDER_WIDTH: f32 = 129.;

/// A row of controls side by side, wrapped when they do not fit.
pub(super) fn craft_row() -> Div {
    div().flex().flex_wrap().items_center().gap(px(7.))
}

/// A group of rows, one below the other.
pub(super) fn section() -> Div {
    div().flex().flex_col().gap(px(6.))
}

/// A group of rows below a line.
pub(super) fn subsection() -> Div {
    section()
        .pt(px(6.))
        .border_t_1()
        .border_color(colors::border())
}

/// A row of `label` with `control` after it at the end of the row. A `muted` label is a field
/// label; the others are plain text.
pub(super) fn control_row(
    label: impl Into<SharedString>,
    control: impl IntoElement,
    muted: bool,
    cx: &App,
) -> Div {
    let theme = Theme::get(cx);
    let color = if muted {
        theme.colors.text_muted
    } else {
        theme.colors.text
    };
    div()
        .flex()
        .items_center()
        .justify_between()
        .gap(px(8.))
        .child(div().flex_none().text_color(color).child(label.into()))
        .child(div().flex_1().max_w(px(SELECT_MAX_WIDTH)).child(control))
}

/// A row of field label `label` with `slider` at the end of the row.
pub(super) fn slider_row(
    label: impl Into<SharedString>,
    slider: impl IntoElement,
    cx: &App,
) -> Div {
    div()
        .flex()
        .items_center()
        .justify_between()
        .gap(px(8.))
        .child(
            div()
                .text_color(Theme::get(cx).colors.text_muted)
                .child(label.into()),
        )
        .child(slider)
}

/// A drop-down that is at least as wide as its widest option, as a native drop-down.
pub(super) fn select(
    id: impl Into<SharedString>,
    aria_label: impl Into<SharedString>,
    placeholder: &'static str,
    cx: &mut App,
) -> Entity<Select> {
    select_with(id, aria_label, placeholder, |select, _| select, cx)
}

/// A drop-down like [`select`] with the options of `configure`.
pub(super) fn select_with(
    id: impl Into<SharedString>,
    aria_label: impl Into<SharedString>,
    placeholder: &'static str,
    configure: impl FnOnce(Select, &mut Context<Select>) -> Select,
    cx: &mut App,
) -> Entity<Select> {
    let fit = move |select: Select, cx: &mut Context<Select>| {
        let select = select
            .fit_widest_option(px(SELECT_MAX_WIDTH))
            .placeholder(placeholder);
        configure(select, cx)
    };
    choice::select_with(id, aria_label, fit, cx)
}

/// A button with a debug selector of its `id`.
pub(super) fn button(
    id: impl Into<String>,
    label: impl Into<SharedString>,
    disabled: bool,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> Div {
    let id = id.into();
    tagged(
        id.clone(),
        Button::new(SharedString::from(id), label)
            .disabled(disabled)
            .on_click(on_click),
    )
}

impl ItemControls {
    /// The row of item dialogs: Enchant, Anoint, Corrupt, and Add Implicit, by the capabilities
    /// of the item.
    pub(super) fn render_dialog_row(
        item: &DisplayItemView,
        busy: bool,
        loaded: bool,
        cx: &mut Context<Self>,
    ) -> Option<Div> {
        let buttons = dialog_buttons(&item.craft_state);
        if buttons.is_empty() {
            return None;
        }
        Some(craft_row().children(buttons.into_iter().map(|kind| {
            let label = kind.label();
            button(
                format!("display-dialog-{label}"),
                label,
                busy || (kind.needs_game_data() && !loaded),
                cx.listener(move |_, _, _, cx| cx.emit(ItemControlsEvent::Dialog(kind))),
            )
        })))
    }
}

/// Shows the saved number without replacing a draft for the same target.
pub(super) fn sync_number(
    field: &Entity<NumberField>,
    value: u32,
    target_changed: bool,
    busy: bool,
    cx: &mut App,
) {
    let value = Some(f64::from(value));
    field.update(cx, |field, cx| {
        if target_changed || field.value() != value {
            field.set_value(value, cx);
        }
        field.set_disabled(busy, cx);
    });
}
