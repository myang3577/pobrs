//! The layout of the Notes tab: one text column with the toolbar above the notes.

use gpui::{Context, IntoElement, Render, Window, div, prelude::*, px, relative};
use rubigo::Theme;

use super::{NOTES_CONTEXT, NotesTab, NotesView};
use crate::widgets::form::muted;

/// Greatest width of the text column, so that a line stays easy to read.
const COLUMN_WIDTH: f32 = 860.;
/// Lowest height of the notes.
const MIN_NOTES_HEIGHT: f32 = 160.;

impl Render for NotesTab {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let has_build = self.session.read(cx).build().is_some();
        let theme = Theme::get(cx);
        let page = div()
            .id("notes-tab")
            .text_size(theme.text.size)
            .line_height(relative(theme.text.line_height))
            .flex()
            .flex_1()
            .flex_col()
            .items_center()
            .p(px(16.))
            .min_h_0()
            .overflow_y_scroll();
        if !has_build {
            return page.child(muted("Import a build to edit its notes.", cx));
        }
        let text = div()
            .debug_selector(|| "notes-text".to_owned())
            .key_context(NOTES_CONTEXT)
            .relative()
            .flex()
            .flex_1()
            .min_h(px(MIN_NOTES_HEIGHT))
            .child(self.area.clone());
        page.child(
            div()
                .debug_selector(|| "notes-column".to_owned())
                .flex()
                .flex_1()
                .flex_col()
                .w_full()
                .max_w(px(COLUMN_WIDTH))
                .rounded(theme.border.panel_radius)
                .border(theme.border.width)
                .border_color(theme.colors.hairline)
                .bg(theme.colors.surface)
                .child(self.render_toolbar(cx))
                .child(text)
                .when(self.view == NotesView::Edit, |column| {
                    column.child(Self::render_hints(cx))
                }),
        )
    }
}
