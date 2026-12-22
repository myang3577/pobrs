//! Header row, toolbar, search bar, and right-column Import panel for [`super::BuildsHome`].

use gpui::{Context, Div, FontWeight, ParentElement, Styled, div, prelude::*, px};
use rubigo::{Button, Theme};

use super::{BuildsHome, BuildsHomeEvent};
use crate::header::game_metadata::display_build_name;
use crate::home::document_home::{DocumentHome, back_button, home_header_row, home_title};
use crate::widgets::import_code::ImportCodeBox;

impl BuildsHome {
    /// Top row of the Builds home page: Back button returning to the open build and page title.
    pub(super) fn render_header_row(&self, cx: &Context<Self>) -> Div {
        let back_label = self.session.read(cx).build().map_or_else(
            || "\u{2190} Back".to_owned(),
            |build| {
                let name = build
                    .session
                    .active_build_name
                    .as_deref()
                    .map_or("Unnamed build", display_build_name);
                format!("\u{2190} Back to {name}")
            },
        );

        home_header_row(cx)
            .child(back_button("builds-home-back", back_label, cx))
            .child(home_title("builds-home-title", "Builds", cx))
    }

    /// Action toolbar (New build, New Folder, Open/Save XML) and search/sort/filter controls.
    pub(super) fn render_toolbar(&self, cx: &Context<Self>) -> Div {
        let theme = Theme::get(cx);
        let busy = self.state.busy;
        let can_save_xml = self.session.read(cx).build().is_some();

        div()
            .flex()
            .flex_col()
            .gap(px(8.))
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap(px(6.))
                    .child(
                        Button::new("builds-new", "New build")
                            .compact()
                            .text_size(theme.text.compact)
                            .disabled(busy)
                            .on_click(cx.listener(|_, _, _, cx| {
                                cx.emit(BuildsHomeEvent::NewBuild);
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
                        Button::new("builds-open-xml", "Open build file\u{2026}")
                            .compact()
                            .text_size(theme.text.compact)
                            .disabled(busy)
                            .on_click(cx.listener(|this, _, _, cx| this.open_xml_file(cx))),
                    )
                    .child(
                        Button::new("builds-save-xml", "Save XML file\u{2026}")
                            .compact()
                            .text_size(theme.text.compact)
                            .disabled(busy || !can_save_xml)
                            .on_click(cx.listener(|this, _, _, cx| this.save_xml_file(cx))),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap(px(8.))
                    .child(
                        div()
                            .debug_selector(|| "builds-search".to_owned())
                            .flex_1()
                            .min_w(px(200.))
                            .child(self.state.search_input.clone()),
                    )
                    .child(div().min_w(px(160.)).child(self.sort_select.clone()))
                    .child(div().min_w(px(130.)).child(self.game_select.clone())),
            )
    }

    /// Right-column Import section: build code/XML/link box and Import button.
    pub(super) fn render_import_panel(&self, cx: &Context<Self>) -> Div {
        let theme = Theme::get(cx);
        let code = self.import_box.read(cx);
        let can_import = !self.state.busy && code.can_import();
        let label = code.import_label();

        div()
            .flex()
            .flex_col()
            .gap(px(8.))
            .child(
                div()
                    .text_size(theme.text.size)
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(theme.colors.text)
                    .child("Import"),
            )
            .child(self.import_box.clone())
            .child(
                div().flex().items_center().child(
                    Button::new("builds-home-import", label)
                        .compact()
                        .text_size(theme.text.compact)
                        .disabled(!can_import)
                        .on_click(cx.listener(|this, _, _, cx| this.submit_import(cx))),
                ),
            )
    }

    /// Reads the right-column Import box and imports it as a new build.
    pub fn submit_import(&mut self, cx: &mut Context<Self>) {
        if self.state.busy || !self.import_box.read(cx).can_import() {
            return;
        }
        self.import_box.update(cx, ImportCodeBox::read);
        cx.notify();
    }
}
