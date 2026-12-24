//! Import panel of [`super::AtlasHome`]: accepts a `PoE` 1 Atlas link or bare code,
//! or a `PoE` 2 `pobrs-atlas:` share code, displays inline errors (including unknown node IDs),
//! and emits [`AtlasHomeEvent::Import`].

use gpui::{Context, IntoElement, div, prelude::*, px};
use rubigo::{Button, IconName, Panel, Theme};

use super::{AtlasHome, AtlasHomeEvent};
use crate::widgets::form::muted;

const HELP: &str = "Works with PoE 1 links from pathofexile.com and with pobrs codes of PoE 2. PoE 2 \
                    has no official atlas link.";

impl AtlasHome {
    /// Text input of the import panel.
    #[must_use]
    pub const fn import_input(&self) -> &gpui::Entity<rubigo::TextInput> {
        &self.import_input
    }

    /// Current inline error of the import panel, if any.
    #[must_use]
    pub fn import_error(&self) -> Option<&str> {
        self.import_error.as_deref()
    }

    /// Replaces the text in the import panel and clears any inline error.
    pub fn set_import_text(&mut self, text: &str, cx: &mut Context<Self>) {
        self.import_input
            .update(cx, |input, cx| input.set_text(text.to_owned(), cx));
        self.import_error = None;
        cx.notify();
    }

    /// Shows `text` and an inline `error` in the import panel (for example after pasting an atlas
    /// link with unknown node IDs).
    pub fn show_import_error(&mut self, text: &str, error: String, cx: &mut Context<Self>) {
        if self.import_input.read(cx).text().trim() != text {
            self.import_input
                .update(cx, |input, cx| input.set_text(text.to_owned(), cx));
        }
        self.import_error = Some(error);
        cx.notify();
    }

    /// Emits [`AtlasHomeEvent::Import`] for the non-empty trimmed import panel text.
    pub fn submit_import(&mut self, cx: &mut Context<Self>) {
        if self.state.busy {
            return;
        }
        let raw = self.import_input.read(cx).text().trim().to_owned();
        if raw.is_empty() {
            return;
        }
        self.import_error = None;
        cx.emit(AtlasHomeEvent::Import(raw));
        cx.notify();
    }

    /// The import panel: the field for a link or a code, its error, and Import.
    pub(super) fn render_import_panel(&self, cx: &Context<Self>) -> impl IntoElement + use<> {
        let theme = Theme::get(cx);
        let can_import = !self.state.busy && !self.import_input.read(cx).text().trim().is_empty();
        Panel::new("Import an atlas tree")
            .icon(IconName::Import, theme.colors.accent)
            .flex_none()
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(12.))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(8.))
                            .child(
                                div()
                                    .debug_selector(|| "atlas-home-import-input".to_owned())
                                    .flex_1()
                                    .min_w_0()
                                    .child(self.import_input.clone()),
                            )
                            .child(
                                Button::new("atlas-home-import", "Import")
                                    .icon(IconName::Import)
                                    .primary()
                                    .disabled(!can_import)
                                    .on_click(cx.listener(|this, _, _, cx| this.submit_import(cx))),
                            ),
                    )
                    .children(self.import_error.as_ref().map(|error| {
                        div()
                            .debug_selector(|| "atlas-home-import-error".to_owned())
                            .text_color(theme.colors.danger)
                            .child(error.clone())
                    }))
                    .child(muted(HELP, cx).debug_selector(|| "atlas-home-import-hint".to_owned())),
            )
    }
}
