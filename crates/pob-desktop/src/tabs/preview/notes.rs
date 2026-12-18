//! The Notes section of the Preview tab: the build notes in their colours.

use gpui::{App, Div, HighlightStyle, Hsla, ParentElement, Styled, StyledText, px, rgb};
use pob_workbench::views::preview::preview_notes;
use rubigo::Theme;

use super::render::{panel, titled_section};

/// The Notes section. `None` when the notes have no visible text.
pub(super) fn render_notes(notes: &str, cx: &App) -> Option<Div> {
    let notes = preview_notes(notes)?;
    let theme = Theme::get(cx);
    let colors = notes.colors.into_iter().map(|(range, color)| {
        let color: Hsla = rgb(color).into();
        (
            range,
            HighlightStyle {
                color: Some(color),
                ..HighlightStyle::default()
            },
        )
    });
    Some(
        titled_section("Notes", "preview-notes", theme).child(
            panel(theme)
                .px(px(12.))
                .py(px(10.))
                .line_height(gpui::relative(1.45))
                .child(StyledText::new(notes.text).with_highlights(colors)),
        ),
    )
}
