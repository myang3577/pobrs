//! Right-column Import box of [`super::AtlasHome`]: accepts a `PoE` 1 Atlas link or bare code,
//! or a `PoE` 2 `pobrs-atlas:` share code, displays inline errors (including unknown node IDs),
//! and emits [`AtlasHomeEvent::Import`].

use gpui::{Context, Div, FontWeight, ParentElement, Styled, div, prelude::*, px};
use rubigo::{Button, Theme};

use super::{AtlasHome, AtlasHomeEvent};
use crate::widgets::colors;
use crate::widgets::context_menu::mod_key;

/// Width of the right-hand Import column, matching the Builds home page.
const RIGHT_COLUMN_WIDTH_PX: f32 = 330.;

impl AtlasHome {
    /// Text input of the right-column Import box.
    #[must_use]
    pub const fn import_input(&self) -> &gpui::Entity<rubigo::TextInput> {
        &self.import_input
    }

    /// Current inline error of the Import box, if any.
    #[must_use]
    pub fn import_error(&self) -> Option<&str> {
        self.import_error.as_deref()
    }

    /// Replaces the text in the Import box and clears any inline error.
    pub fn set_import_text(&mut self, text: &str, cx: &mut Context<Self>) {
        self.import_input
            .update(cx, |input, cx| input.set_text(text.to_owned(), cx));
        self.import_error = None;
        cx.notify();
    }

    /// Shows `text` and an inline `error` in the Import box (for example after pasting an atlas
    /// link with unknown node IDs).
    pub fn show_import_error(&mut self, text: &str, error: String, cx: &mut Context<Self>) {
        if self.import_input.read(cx).text().trim() != text {
            self.import_input
                .update(cx, |input, cx| input.set_text(text.to_owned(), cx));
        }
        self.import_error = Some(error);
        cx.notify();
    }

    /// Emits [`AtlasHomeEvent::Import`] for the non-empty trimmed Import box text.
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

    /// Right-column Import panel: label, URL/code input, inline error, Import button, and paste
    /// shortcut hint.
    pub(super) fn render_import_column(&self, cx: &Context<Self>) -> Div {
        let theme = Theme::get(cx);
        let can_import = !self.state.busy && !self.import_input.read(cx).text().trim().is_empty();
        let hint = format!(
            "PoE 1 accepts official pathofexile.com links. PoE 2 uses pobrs share codes (there is \
             no official PoE 2 atlas link yet). You can also paste anywhere with {}.",
            mod_key("V")
        );

        div()
            .w(px(RIGHT_COLUMN_WIDTH_PX))
            .flex_none()
            .flex()
            .flex_col()
            .gap(px(12.))
            .p(px(16.))
            .border_l_1()
            .border_color(colors::border())
            .bg(theme.colors.surface)
            .child(
                div()
                    .text_size(theme.text.size)
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(theme.colors.text)
                    .child("Import"),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(4.))
                    .text_color(theme.colors.text_muted)
                    .child("Atlas link or pobrs code")
                    .child(
                        div()
                            .debug_selector(|| "atlas-home-import-input".to_owned())
                            .w_full()
                            .child(self.import_input.clone()),
                    ),
            )
            .when_some(self.import_error.as_ref(), |col, error| {
                col.child(
                    div()
                        .debug_selector(|| "atlas-home-import-error".to_owned())
                        .text_size(theme.text.compact)
                        .text_color(theme.colors.danger)
                        .child(error.clone()),
                )
            })
            .child(
                div().flex().items_center().child(
                    div()
                        .debug_selector(|| "atlas-home-import".to_owned())
                        .child(
                            Button::new("atlas-home-import", "Import")
                                .primary()
                                .compact()
                                .text_size(theme.text.compact)
                                .disabled(!can_import)
                                .on_click(cx.listener(|this, _, _, cx| this.submit_import(cx))),
                        ),
                ),
            )
            .child(
                div()
                    .debug_selector(|| "atlas-home-import-hint".to_owned())
                    .text_size(theme.text.compact)
                    .text_color(theme.colors.text_muted)
                    .child(hint),
            )
    }
}
