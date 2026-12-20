//! Toolbar, search bar, and bottom save form rendering for [`super::BuildsModal`].

use gpui::{Context, Div, ParentElement, Styled, div, prelude::*, px};
use rubigo::{Button, Theme};

use super::forms::render_name_hint;
use super::rules::{SelectedRow, has_separator};
use super::{BuildsModal, BuildsModalEvent};
use crate::dialogs::form_helpers::labeled_field;

impl BuildsModal {
    pub(super) fn render_toolbar(&self, cx: &Context<Self>) -> Div {
        let theme = Theme::get(cx);
        let has_sel = self.selected.is_some();
        let busy = self.busy;
        let selected = self.selected.clone();

        div()
            .flex()
            .flex_col()
            .gap(px(6.))
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap(px(6.))
                    .child(
                        Button::new("builds-new", "New")
                            .compact()
                            .text_size(theme.text.compact)
                            .disabled(!self.options.allow_new_build)
                            .on_click(cx.listener(|_, _, _, cx| {
                                cx.emit(BuildsModalEvent::NewBuild);
                            })),
                    )
                    .child(
                        Button::new("builds-new-folder", "New Folder")
                            .compact()
                            .text_size(theme.text.compact)
                            .disabled(busy)
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.open_new_folder(window, cx);
                            })),
                    )
                    .child(
                        Button::new("builds-open", "Open")
                            .compact()
                            .text_size(theme.text.compact)
                            .disabled(busy || !has_sel)
                            .on_click({
                                let sel = selected.clone();
                                cx.listener(move |this, _, _, cx| {
                                    if let Some(row) = &sel {
                                        this.open_row(row.clone(), cx);
                                    }
                                })
                            }),
                    )
                    .child(row_action_button(
                        "builds-copy",
                        "Copy",
                        "copy",
                        busy,
                        selected.clone(),
                        cx,
                    ))
                    .child(row_action_button(
                        "builds-rename",
                        "Rename",
                        "rename",
                        busy,
                        selected.clone(),
                        cx,
                    ))
                    .child(row_action_button(
                        "builds-delete",
                        "Delete",
                        "delete",
                        busy,
                        selected,
                        cx,
                    ))
                    .child(div().min_w(px(160.)).child(self.sort_select.clone()))
                    .child(div().min_w(px(130.)).child(self.game_select.clone())),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .child(
                        div()
                            .text_size(theme.text.compact)
                            .text_color(theme.colors.text_muted)
                            .child("Search"),
                    )
                    .child(
                        div()
                            .debug_selector(|| "builds-search".to_owned())
                            .flex_1()
                            .child(self.search_input.clone()),
                    ),
            )
    }

    pub(super) fn render_save_form(&self, cx: &Context<Self>) -> Div {
        let can_save = self.session.read(cx).build().is_some();
        let raw = self.save_input.read(cx).text().to_string();
        let trimmed = raw.trim();
        let bad_sep = has_separator(trimmed);
        let label = self.save_button_label(cx);
        let disabled = self.busy || !can_save || trimmed.is_empty() || bad_sep;

        div()
            .flex()
            .flex_wrap()
            .items_end()
            .gap(px(8.))
            .child(
                labeled_field("Build name", self.save_input.clone(), cx)
                    .flex_1()
                    .min_w(px(200.)),
            )
            .child(
                Button::new("builds-save-submit", label)
                    .compact()
                    .disabled(disabled)
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.submit_save_form(window, cx);
                    })),
            )
            .when(bad_sep, |el| el.child(render_name_hint(cx)))
    }
}

fn row_action_button(
    id: &'static str,
    label: &'static str,
    action: &'static str,
    busy: bool,
    selected: Option<SelectedRow>,
    cx: &Context<BuildsModal>,
) -> Button {
    let disabled = busy || selected.is_none();
    Button::new(id, label)
        .compact()
        .text_size(Theme::get(cx).text.compact)
        .disabled(disabled)
        .on_click(cx.listener(move |this, _, window, cx| {
            if let Some(row) = &selected {
                this.start_row_action(row.clone(), action, window, cx);
            }
        }))
}
