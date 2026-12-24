//! The toolbar of the Notes tab: a swatch for each color code, the switch of the color codes, and
//! the switch between the edit view and the read view.

use gpui::{Context, Div, IntoElement, Role, SharedString, Stateful, div, prelude::*, px, rgb};
use pob_session::edit::notes::{COLOR_BUTTONS, ColorButton};
use rubigo::{Button, FocusableRow, IconName, TextTooltip, Theme};

use super::{NotesTab, NotesView, ToggleColorCodes, ToggleReadView};
use crate::widgets::context_menu::mod_key;
use crate::widgets::form::view_switch::view_switch;

/// Side of a color button.
const BUTTON_SIZE: f32 = 32.;
/// Diameter of the color in its button.
const SWATCH_SIZE: f32 = 16.;

impl NotesTab {
    fn swatch(button: &ColorButton, cx: &Context<Self>) -> Stateful<Div> {
        let theme = Theme::get(cx);
        let colors = theme.controls.button;
        let code = button.code;
        let tooltip: SharedString = format!("{} color", button.label).into();
        div()
            .id(button.label)
            .debug_selector(|| button.label.to_owned())
            .role(Role::Button)
            .aria_label(tooltip.clone())
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .size(px(BUTTON_SIZE))
            .rounded(theme.border.radius)
            .bg(colors.bg.normal)
            .cursor_pointer()
            .hover(|style| style.bg(colors.bg.hover))
            .active(|style| style.bg(colors.bg.active))
            .focusable_row(theme)
            .tooltip(move |_, cx| cx.new(|_| TextTooltip(tooltip.clone())).into())
            .on_click(cx.listener(move |this, _, window, cx| {
                this.color_selection(code, window, cx);
            }))
            .child(
                div()
                    .size(px(SWATCH_SIZE))
                    .rounded_full()
                    .bg(rgb(button.color)),
            )
    }

    fn view_buttons(&self, cx: &Context<Self>) -> Div {
        let button = |id, label, icon, view, tooltip| {
            let shown = self.view == view;
            let button = Button::new(id, label)
                .icon(icon)
                .tooltip(tooltip)
                .on_click(cx.listener(move |this, _, window, cx| {
                    if this.view != view {
                        this.toggle_view(&ToggleReadView, window, cx);
                    }
                }));
            (button, shown)
        };
        view_switch(
            [
                button(
                    "notes-edit",
                    "Edit",
                    IconName::Pencil,
                    NotesView::Edit,
                    "Change the notes.",
                ),
                button(
                    "notes-read",
                    "Read",
                    IconName::BookOpen,
                    NotesView::Read,
                    "Show the colored text only, so that you cannot change it by mistake.",
                ),
            ],
            cx,
        )
        .flex_none()
    }

    pub(super) fn render_toolbar(&self, cx: &Context<Self>) -> impl IntoElement {
        let theme = Theme::get(cx);
        let editing = self.view == NotesView::Edit;
        div()
            .flex()
            .flex_none()
            .flex_wrap()
            .items_center()
            .justify_between()
            .gap(theme.space.md)
            .px(theme.space.lg)
            .py(theme.space.md)
            .border_b(theme.border.width)
            .border_color(theme.colors.hairline)
            .when(editing, |bar| {
                bar.child(
                    div()
                        .flex()
                        .flex_wrap()
                        .gap(theme.space.sm)
                        .children(COLOR_BUTTONS.iter().map(|button| Self::swatch(button, cx))),
                )
            })
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap(theme.space.md)
                    .ml_auto()
                    .when(editing, |bar| {
                        bar.child(
                            Button::new("notes-toggle-codes", "Show color codes")
                                .pressed(self.show_codes)
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.toggle_codes(&ToggleColorCodes, window, cx);
                                })),
                        )
                    })
                    .child(self.view_buttons(cx)),
            )
    }

    /// How to color and zoom the text, below it.
    pub(super) fn render_hints(&self, cx: &Context<Self>) -> impl IntoElement {
        let theme = Theme::get(cx);
        let zoom = format!(
            "Text size: {}, {}, or {} and the wheel. {} resets it.",
            mod_key("+"),
            mod_key("-"),
            if cfg!(target_os = "macos") {
                "Cmd"
            } else {
                "Ctrl"
            },
            mod_key("0"),
        );
        let color = "Select text and choose a color. For another color, type ^ and a number from \
                     0 to 9, or ^x and a hex code such as FF9900.";
        div()
            .flex()
            .flex_col()
            .flex_none()
            .px(theme.space.lg)
            .py(theme.space.md)
            .border_t(theme.border.width)
            .border_color(theme.colors.hairline)
            .text_size(theme.text.small)
            .text_color(theme.colors.text_muted)
            .when(self.view == NotesView::Edit, |hints| hints.child(color))
            .child(zoom)
    }
}
