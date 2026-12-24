//! Toolbar, reorderable row list, and delete dialog rendering for [`super::ManageLoadoutsModal`].

use gpui::{
    AnyElement, ClickEvent, Context, Div, ElementId, IntoElement, KeyDownEvent, ParentElement,
    SharedString, Stateful, Styled, div, prelude::*, px,
};
use pob_session::BuildView;
use pob_session::views::set_views::NamedLoadoutView;
use rubigo::{Button, FocusableRow, Modal, Theme};

use super::{LoadoutDrag, ManageLoadoutsModal};
use crate::actions::in_text_control;
use crate::dialogs::sets::render_error_box;
use crate::header::loadouts::is_active_loadout;
use crate::widgets::colors;
use crate::widgets::form::toggle_button::ToggleButton;
use crate::widgets::sets::DragGhost;

/// Formats a loadout row label for the `Manage Loadouts` list.
#[must_use]
pub fn format_loadout_row(build: &BuildView, loadout: &NamedLoadoutView) -> String {
    let summary = if loadout.class_label.is_empty() {
        format!("{} points", loadout.points_used)
    } else {
        format!("{}, {} points", loadout.class_label, loadout.points_used)
    };
    if is_active_loadout(build, loadout) {
        format!("{} ({summary})  (Current)", loadout.name)
    } else {
        format!("{} ({summary})", loadout.name)
    }
}

impl ManageLoadoutsModal {
    pub(super) fn render_toolbar(
        &self,
        has_selection: bool,
        can_delete: bool,
        cx: &Context<Self>,
    ) -> Div {
        let theme = Theme::get(cx);
        let busy = self.busy;
        div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap(px(6.))
            .child(
                Button::new("loadout-new", "New")
                    .compact()
                    .text_size(theme.text.compact)
                    .disabled(busy)
                    .on_click(cx.listener(|this, _, window, cx| this.open_new(window, cx))),
            )
            .child(
                Button::new("loadout-rename", "Rename")
                    .compact()
                    .text_size(theme.text.compact)
                    .disabled(busy || !has_selection)
                    .on_click(cx.listener(|this, _, window, cx| this.open_rename(window, cx))),
            )
            .child(
                Button::new("loadout-copy", "Copy")
                    .compact()
                    .text_size(theme.text.compact)
                    .disabled(busy || !has_selection)
                    .on_click(cx.listener(|this, _, window, cx| this.open_copy(window, cx))),
            )
            .child(
                Button::new("loadout-delete", "Delete")
                    .danger()
                    .compact()
                    .text_size(theme.text.compact)
                    .disabled(busy || !has_selection || !can_delete)
                    .on_click(cx.listener(|this, _, _, cx| this.open_delete(cx))),
            )
            .child(
                Button::new("loadout-custom", "New/Copy Custom")
                    .compact()
                    .text_size(theme.text.compact)
                    .disabled(busy)
                    .on_click(cx.listener(|this, _, window, cx| this.open_custom(window, cx))),
            )
    }

    pub(super) fn render_list(
        &self,
        build: Option<&BuildView>,
        loadouts: &[NamedLoadoutView],
        cx: &Context<Self>,
    ) -> Stateful<Div> {
        let theme = Theme::get(cx);
        let can_drag = !self.busy && loadouts.len() > 1;
        let mut list = div()
            .id("loadout-manage-list")
            .flex()
            .flex_col()
            .gap(px(3.))
            .min_h(px(154.))
            .max_h(px(224.))
            .p(px(4.))
            .overflow_y_scroll()
            .border_1()
            .border_color(colors::border())
            .bg(theme.colors.background);

        for (index, loadout) in loadouts.iter().enumerate() {
            let selected = self.selected_name.as_deref() == Some(loadout.name.as_str());
            let label =
                build.map_or_else(|| loadout.name.clone(), |b| format_loadout_row(b, loadout));
            let name_for_click = loadout.name.clone();
            let name_for_key = loadout.name.clone();
            let loadout_for_dbl = loadout.clone();
            let drag_label: SharedString = loadout.name.clone().into();

            let mut row = div()
                .id(ElementId::Name(format!("loadout-row-{index}").into()))
                .debug_selector(move || format!("loadout-row-{index}"))
                .toggle_button(selected)
                .aria_label(label.clone())
                .w_full()
                .px(px(6.))
                .py(px(3.))
                .text_size(theme.text.compact)
                .focusable_row(theme)
                .cursor_pointer()
                .when(selected, |el| {
                    el.bg(theme.colors.accent)
                        .text_color(theme.colors.background)
                })
                .when(!selected, |el| {
                    el.text_color(theme.colors.text)
                        .hover(|style| style.bg(theme.controls.button.bg.hover))
                })
                .on_click(cx.listener(move |this, event: &ClickEvent, _, cx| {
                    this.selected_name = Some(name_for_click.clone());
                    if event.click_count() == 2 {
                        this.activate(&loadout_for_dbl, cx);
                    }
                    cx.notify();
                }))
                .on_key_down(cx.listener(move |this, event: &KeyDownEvent, window, cx| {
                    if event.keystroke.key == "f2" && !in_text_control(window) {
                        cx.stop_propagation();
                        this.selected_name = Some(name_for_key.clone());
                        this.open_rename(window, cx);
                    }
                }))
                .child(label);

            if can_drag {
                row = row
                    .on_drag(LoadoutDrag { index }, move |_, _, _, cx| {
                        let text = drag_label.clone();
                        cx.new(|_| DragGhost(text))
                    })
                    .can_drop(|dragged, _, _| dragged.is::<LoadoutDrag>())
                    .on_drop(cx.listener(move |this, drag: &LoadoutDrag, _, cx| {
                        this.reorder(drag.index, index, cx);
                    }));
            }
            list = list.child(row);
        }
        list
    }

    pub(super) fn render_delete_dialog(
        &self,
        loadout_name: &str,
        cx: &Context<Self>,
    ) -> AnyElement {
        let busy = self.busy;
        let cancel_esc = cx.entity().downgrade();
        let cancel_btn = cx.entity().downgrade();
        let confirm_btn = cx.entity().downgrade();

        let mut modal = Modal::new("loadout-delete-modal", "Delete Loadout")
            .w(px(460.))
            .on_close(move |_, cx| {
                let _ = cancel_esc.update(cx, Self::cancel_sub_dialog);
            })
            .child(div().child(format!("Are you sure you want to delete '{loadout_name}'?")));

        if let Some(err) = &self.error {
            modal = modal.child(render_error_box(err, cx));
        }

        modal
            .footer(
                Button::new("loadout-delete-confirm", "Delete")
                    .danger()
                    .disabled(busy)
                    .on_click(move |_, _, cx| {
                        let _ = confirm_btn.update(cx, Self::submit_sub_dialog);
                    }),
            )
            .footer(
                Button::new("loadout-delete-cancel", "Cancel")
                    .disabled(busy)
                    .on_click(move |_, _, cx| {
                        let _ = cancel_btn.update(cx, Self::cancel_sub_dialog);
                    }),
            )
            .into_any_element()
    }
}
