//! What a Timeless Jewel does to the passives that it conquers.

use gpui::{AnyElement, Div, FontWeight, div, prelude::*, px};
use pob_session::database::ConqueredPassive;
use rubigo::Theme;

use crate::widgets::keywords::KeywordText;

/// A longer list opens only on a click.
pub(in crate::home::database) const MAX_OPEN_ROWS: usize = 8;
/// The width of the names, which fits almost all of them on one line.
const NAME_PX: f32 = 180.;

/// The name of the new passive, above its note.
fn render_name(name: &str, note: Option<&str>, theme: &Theme) -> Div {
    div()
        .flex()
        .flex_none()
        .flex_col()
        .w(px(NAME_PX))
        .child(
            div()
                .font_weight(FontWeight::SEMIBOLD)
                .child(name.to_owned()),
        )
        .children(note.map(|note| {
            div()
                .text_size(theme.text.small)
                .text_color(theme.colors.text_muted)
                .child(note.to_owned())
        }))
}

pub(in crate::home::database) fn render_conquered(
    passives: &[ConqueredPassive],
    theme: &Theme,
) -> AnyElement {
    let rows = passives.iter().enumerate().map(|(index, passive)| {
        let name = passive.name.as_deref();
        let lines = passive.lines.iter().enumerate();
        div()
            .id(("database-conquered", index))
            .flex()
            .gap(px(10.))
            .px(px(8.))
            .py(px(5.))
            .when(index % 2 == 1, |row| row.bg(theme.colors.surface))
            .children(name.map(|name| render_name(name, passive.note.as_deref(), theme)))
            .child(
                div()
                    .flex()
                    .flex_1()
                    .flex_col()
                    .gap(px(3.))
                    .min_w_0()
                    .children(lines.map(|(line, text)| KeywordText::new(line, text.clone()))),
            )
    });
    div().flex().flex_col().children(rows).into_any_element()
}
