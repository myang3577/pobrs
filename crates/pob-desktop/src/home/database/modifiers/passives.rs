//! The passives that modifiers add to the tree, such as the notables of a cluster jewel.

use gpui::{Context, Div, div, prelude::*, px};
use pob_session::database::EntryEffect;
use rubigo::Theme;

use crate::home::database::DatabasePage;
use crate::home::database::sections::links::{LinkedRows, entry_link};

/// The stats of `passive`, below the text of its modifier.
pub(super) fn passive_stats(passive: &EntryEffect, theme: &Theme) -> Div {
    let lines = passive.effects.iter().flat_map(|block| &block.lines);
    div()
        .text_size(theme.text.small)
        .text_color(theme.colors.text_muted)
        .children(lines.map(|line| div().child(line.clone())))
}

/// The button that opens `passive`, whose row is in `rows`.
pub(super) fn passive_link(
    passive: &EntryEffect,
    rows: &LinkedRows,
    cx: &Context<DatabasePage>,
) -> Div {
    let open = entry_link("database-passive", &passive.entry, rows, cx);
    div().flex().pt(px(4.)).px(px(6.)).child(open)
}
