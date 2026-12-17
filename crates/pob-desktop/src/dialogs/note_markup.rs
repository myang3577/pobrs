//! Shared `BuildPlanner` font and colour markup toolbar helpers for note editor modals.

use std::ops::Range;

use gpui::{
    App, Div, Entity, Focusable, Hsla, ParentElement, SharedString, Styled, Window, div,
    prelude::*, px, rgb,
};
use rubigo::{TextArea, Theme};

use crate::header::point_summary::TextTooltip;
use crate::widgets::colors;

/// Tooltip shown on `BuildPlanner` markup buttons.
pub(crate) const MARKUP_TIP: &str = "Click to insert tag, then type inside the curly braces.";

/// Font formatting markup buttons (`(label, open_tag)`).
pub(crate) const FONT_TAGS: &[(&str, &str)] = &[
    ("Regular", "<r>"),
    ("Bold", "<b>"),
    ("Italic", "<i>"),
    ("Underline", "<u>"),
    ("Small", "<s>"),
    ("Medium", "<m>"),
    ("Large", "<l>"),
];

/// Colour formatting markup buttons (`(label, rgb_hex, open_tag)`).
pub(crate) const COLOUR_TAGS: &[(&str, u32, &str)] = &[
    ("NORMAL", 0xc8_c8_c8, "<rgb(200, 200, 200)>"),
    ("MAGIC", 0x88_88_ff, "<rgb(136, 136, 255)>"),
    ("RARE", 0xff_ff_77, "<rgb(255, 255, 119)>"),
    ("UNIQUE", 0xaf_60_25, "<rgb(175, 96, 37)>"),
    ("RELIC", 0x60_c0_60, "<rgb(96, 192, 96)>"),
    ("GEM", 0x74_ca_bf, "<rgb(116, 202, 191)>"),
    ("FIRE", 0xb9_71_23, "<rgb(185, 113, 35)>"),
    ("COLD", 0x3f_6d_b3, "<rgb(63, 109, 179)>"),
    ("LIGHTNING", 0xad_aa_47, "<rgb(173, 170, 71)>"),
    ("CHAOS", 0xd0_20_90, "<rgb(208, 32, 144)>"),
    ("STRENGTH", 0xe0_50_30, "<rgb(224, 80, 48)>"),
    ("DEXTERITY", 0x70_ff_70, "<rgb(112, 255, 112)>"),
    ("INTELLIGENCE", 0x70_70_ff, "<rgb(112, 112, 255)>"),
    ("POSITIVE", 0x33_ff_77, "<rgb(51, 255, 119)>"),
    ("NEGATIVE", 0xdd_00_22, "<rgb(221, 0, 34)>"),
    ("WARNING", 0xff_99_22, "<rgb(255, 153, 34)>"),
    ("TIP", 0x80_a0_80, "<rgb(128, 160, 128)>"),
    ("CURRENCY", 0xaa_9e_82, "<rgb(170, 158, 130)>"),
];

/// Renders the Font markup row targeting `input`.
pub(crate) fn render_font_markup_row(
    id_prefix: &'static str,
    input: &Entity<TextArea>,
    theme: &Theme,
) -> Div {
    let items: Vec<_> = FONT_TAGS
        .iter()
        .map(|&(label, tag)| (id_prefix, label, tag, theme.colors.text))
        .collect();
    render_markup_row("Font", input, &items, theme)
}

/// Renders the Colour markup row targeting `input`.
pub(crate) fn render_colour_markup_row(
    id_prefix: &'static str,
    input: &Entity<TextArea>,
    theme: &Theme,
) -> Div {
    let items: Vec<_> = COLOUR_TAGS
        .iter()
        .map(|&(label, hex, tag)| (id_prefix, label, tag, rgb(hex).into()))
        .collect();
    render_markup_row("Colour", input, &items, theme)
}

fn render_markup_row(
    row_label: &'static str,
    input: &Entity<TextArea>,
    items: &[(&'static str, &'static str, &'static str, Hsla)],
    theme: &Theme,
) -> Div {
    div()
        .flex()
        .flex_wrap()
        .items_center()
        .gap(px(4.))
        .child(
            div()
                .text_size(theme.text.compact)
                .text_color(theme.colors.text_muted)
                .mr(px(2.))
                .child(row_label),
        )
        .children(items.iter().map(|&(prefix, label, tag, color)| {
            let field = input.clone();
            div()
                .id(SharedString::from(format!("{prefix}-{label}")))
                .px(px(6.))
                .py(px(2.))
                .bg(theme.controls.button.bg.normal)
                .border_1()
                .border_color(colors::border())
                .text_size(theme.text.compact)
                .text_color(color)
                .cursor_pointer()
                .hover(|s| s.bg(theme.controls.button.bg.hover))
                .tooltip(|_, cx| {
                    cx.new(|_| TextTooltip(SharedString::from(MARKUP_TIP)))
                        .into()
                })
                .on_click(move |_, window, cx| wrap_selection(&field, tag, window, cx))
                .child(label)
        }))
}

/// Wraps the selection of `input` in `open_tag` markup and focuses it.
pub(crate) fn wrap_selection(
    input: &Entity<TextArea>,
    open_tag: &str,
    window: &mut Window,
    cx: &mut App,
) {
    input.update(cx, |area, cx| {
        let edit = insert_markup(area.text(), area.selection(), open_tag);
        area.set_text(edit.text, cx);
        area.set_selection(edit.caret..edit.caret, window, cx);
    });
    let focus = input.read(cx).focus_handle(cx);
    window.focus(&focus, cx);
}

/// Inserts `inserted` at the current selection of `input` and focuses it.
pub(crate) fn insert_text_at_selection(
    input: &Entity<TextArea>,
    inserted: &str,
    window: &mut Window,
    cx: &mut App,
) {
    input.update(cx, |area, cx| {
        let selection = area.selection();
        let text = area.text().to_string();
        let (before, rest) = text.split_at(selection.start);
        let after = &rest[selection.end - selection.start..];
        let caret = before.len() + inserted.len();
        area.set_text(format!("{before}{inserted}{after}"), cx);
        area.set_selection(caret..caret, window, cx);
    });
    let focus = input.read(cx).focus_handle(cx);
    window.focus(&focus, cx);
}

/// Text and caret after [`insert_markup`].
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct MarkupEdit {
    pub(crate) text: String,
    pub(crate) caret: usize,
}

/// Wraps `selection` of `text` in `{open_tag}{{selected}}`. Puts the caret inside the braces when
/// nothing is selected, else after the closing brace.
pub(crate) fn insert_markup(text: &str, selection: Range<usize>, open_tag: &str) -> MarkupEdit {
    let (before, rest) = text.split_at(selection.start);
    let (selected, after) = rest.split_at(selection.end - selection.start);
    let wrapped = format!("{open_tag}{{{selected}}}");
    let caret = if selected.is_empty() {
        before.len() + wrapped.len() - 1
    } else {
        before.len() + wrapped.len()
    };
    MarkupEdit {
        text: format!("{before}{wrapped}{after}"),
        caret,
    }
}

#[cfg(test)]
mod tests {
    use super::{MarkupEdit, insert_markup};

    #[test]
    fn wraps_selected_text_and_puts_caret_after_the_closing_brace() {
        assert_eq!(
            insert_markup("hello world", 6..11, "<b>"),
            MarkupEdit {
                text: "hello <b>{world}".to_owned(),
                caret: 16,
            }
        );
    }

    #[test]
    fn puts_caret_inside_empty_braces_without_a_selection() {
        assert_eq!(
            insert_markup("hello <b>{world}", 16..16, "<i>"),
            MarkupEdit {
                text: "hello <b>{world}<i>{}".to_owned(),
                caret: 20,
            }
        );
    }
}
