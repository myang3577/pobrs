//! The passives that modifiers add to the tree, such as the notables of a cluster jewel.

use gpui::{Context, Div, div, prelude::*, px};
use pob_session::database::EntryEffect;
use rubigo::{Button, Theme};

use crate::home::database::DatabasePage;

/// The stats of `passive`, below the text of its modifier.
pub(super) fn passive_stats(passive: &EntryEffect, theme: &Theme) -> Div {
    let lines = passive.effects.iter().flat_map(|block| &block.lines);
    div()
        .text_size(theme.text.small)
        .text_color(theme.colors.text_muted)
        .children(lines.map(|line| div().child(line.clone())))
}

/// The button that opens `passive`.
pub(super) fn passive_link(passive: &EntryEffect, cx: &Context<DatabasePage>) -> Div {
    let id = passive.entry.id.clone();
    let open = Button::new("database-passive", passive.entry.name.clone())
        .compact()
        .on_click(cx.listener(move |this, _, window, cx| {
            this.open_entry(id.clone(), window, cx);
        }));
    let open = div()
        .debug_selector(|| "database-passive".to_owned())
        .child(open);
    div().flex().pt(px(4.)).px(px(6.)).child(open)
}
