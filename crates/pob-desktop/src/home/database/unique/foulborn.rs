//! The Foulborn modifiers of a unique item, each beside the modifier that it replaces.

use gpui::{AnyElement, Div, Hsla, SharedString, div, prelude::*, px, rgb};
use pob_data_gen::game_data::FoulbornModDef;
use rubigo::Theme;

use crate::home::database::modifiers::MODIFIER_COLOR;
use crate::widgets::keywords::KeywordText;

/// A row with the original modifier on the left and its Foulborn form on the right.
fn row(original: Div, foulborn: Div, theme: &Theme) -> Div {
    div()
        .flex()
        .gap(px(16.))
        .px(px(8.))
        .py(px(6.))
        .border_b_1()
        .border_color(theme.colors.hairline)
        .children([original, foulborn].map(|side| side.flex_1().min_w_0()))
}

/// The `lines` of the modifier `index` on the side `side`.
fn modifier(side: &str, index: usize, lines: &[String], color: Hsla) -> Div {
    let id = format!("database-{side}-{index}");
    let texts = lines.iter().enumerate().map(|(line, text)| {
        KeywordText::new(SharedString::from(format!("{id}-{line}")), text.clone())
    });
    let texts: Vec<KeywordText> = texts.collect();
    div()
        .debug_selector(move || id)
        .flex()
        .flex_col()
        .gap(px(3.))
        .text_color(color)
        .children(texts)
}

pub(in crate::home::database) fn render_foulborn(
    mods: &[FoulbornModDef],
    theme: &Theme,
) -> AnyElement {
    let header = row(div().child("Original"), div().child("Foulborn"), theme)
        .bg(theme.colors.surface)
        .text_color(theme.colors.text_muted);
    let rows = mods.iter().enumerate().map(|(index, def)| {
        let original = modifier("original", index, &def.original, theme.colors.text);
        let foulborn = modifier("foulborn", index, &def.mutated, rgb(MODIFIER_COLOR).into());
        row(original, foulborn, theme)
    });
    div()
        .flex()
        .flex_col()
        .child(header)
        .children(rows)
        .into_any_element()
}
