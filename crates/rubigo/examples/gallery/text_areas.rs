use gpui::{
    AppContext, Context, Div, Entity, Hsla, IntoElement, Render, SharedString, Subscription,
    Window, div, prelude::*, px, rgb,
};
use rubigo::{ColorSpan, Label, TextArea, Theme};

use super::view::{row, section};

/// Multi-line text areas in every state: wrapped/scrollable, no wrap, one row, colored spans,
/// placeholder + tab insertion, read-only monospace, and disabled.
pub(super) struct TextAreas {
    areas: Vec<(&'static str, Entity<TextArea>)>,
    one_row: Entity<TextArea>,
    last_event: SharedString,
    _subscriptions: Vec<Subscription>,
}

/// A lined one-row code box that submits on Enter.
fn one_row_area(window: &mut Window, cx: &mut Context<TextArea>) -> TextArea {
    TextArea::new(window, cx)
        .aria_label("One-row code")
        .soft_wrap(false)
        .rows(1)
        .submit_on_enter(true)
        .like_input()
        .mono()
        .text_content("eNrtXN1v2zYQf8-fYvB7J8mWv-ArAuyhS4G9DNjr3sBQVKyFkhFKmY8F-9eLlEmVImfdvnvWS")
}

impl TextAreas {
    pub(super) fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let wrapped = cx.new(|cx| {
            TextArea::new(window, cx)
                .aria_label("Wrapped notes")
                .text_content(
                    "Soft wrapping splits long sentences at word boundaries inside the viewport.\n\n\
                     Up and Down preserve the goal column across short lines.\n\
                     Use Page Up, Page Down, or the vertical scrollbar to inspect longer documents.\n\
                     Undo groups consecutive typing and splits on newlines, pastes, or pauses.\n\
                     Line six ensures the vertical scrollbar thumb appears.",
                )
        });

        let unwrapped = cx.new(|cx| {
            TextArea::new(window, cx)
                .aria_label("Unwrapped lines")
                .soft_wrap(false)
                .mono()
                .text_content(
                    "Without soft wrap, every line stays on one row and the area scrolls sideways.\n\
                     \tTabs keep their stops: column\tvalue\tunit\n\
                     The horizontal scrollbar appears while scrolling or on hover.",
                )
        });

        let one_row = cx.new(|cx| one_row_area(window, cx));

        let colored_sample = "# Release checklist\n\
                              ok: All unit checks pass\n\
                              warn: Review scroll bounds\n\
                              note: Per-run colors update on edit";
        let colored = cx.new(|cx| {
            TextArea::new(window, cx)
                .aria_label("Colored spans")
                .text_content(colored_sample)
                .color_spans(highlight_lines(colored_sample))
        });

        let placeholder = cx.new(|cx| {
            TextArea::new(window, cx)
                .placeholder("Type here. Tab inserts a tab stop; Shift-Tab leaves the field.")
                .tab_inserts_tab(true)
        });

        let read_only = cx.new(|cx| {
            TextArea::new(window, cx)
                .aria_label("Read-only monospace")
                .mono()
                .read_only()
                .text_content(
                    "status: ready\n\
                     lines: 4\n\
                     mode: read-only\n\
                     Select and copy remain active.",
                )
        });

        let disabled = cx.new(|cx| {
            let mut area = TextArea::new(window, cx)
                .aria_label("Disabled text area")
                .text_content("Disabled text areas ignore focus and input.");
            area.set_disabled(true, cx);
            area
        });

        let areas = vec![
            ("Wrapped & scrollable", wrapped),
            ("No wrap (scrolls sideways)", unwrapped),
            ("Colored spans", colored.clone()),
            ("Placeholder (Tab indents)", placeholder),
            ("Read-only (mono)", read_only),
            ("Disabled", disabled),
        ];

        let mut subscriptions = Vec::new();
        let named = areas.iter().map(|(name, area)| (*name, area.clone()));
        for (name, area) in named.chain([("One row", one_row.clone())]) {
            let is_colored = area == colored;
            subscriptions.push(cx.subscribe(&area, move |this, area, event, cx| {
                let text = area.read(cx).text().clone();
                if is_colored {
                    let spans = highlight_lines(&text);
                    area.update(cx, |area, cx| area.set_color_spans(spans, cx));
                }
                let lines = text.split('\n').count();
                this.last_event =
                    format!("{name}: {event:?} ({} chars, {lines} lines)", text.len()).into();
                cx.notify();
            }));
        }

        Self {
            areas,
            one_row,
            last_event:
                "Edit a text area, press Enter for new lines, or drag to select across rows.".into(),
            _subscriptions: subscriptions,
        }
    }
}

impl Render for TextAreas {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        section("Text areas", cx)
            .child(
                row(cx)
                    .flex_wrap()
                    .items_start()
                    .children(self.areas.iter().map(|(name, area)| cell(name, area, cx)))
                    .child(field(
                        "One row (lined, Enter submits)",
                        self.one_row.clone(),
                        cx,
                    )),
            )
            .child(Label::new(self.last_event.clone()).muted())
    }
}

fn cell(name: &'static str, area: &Entity<TextArea>, cx: &Context<TextAreas>) -> Div {
    field(name, div().w_full().h(px(108.)).child(area.clone()), cx)
}

fn field(name: &'static str, body: impl IntoElement, cx: &Context<TextAreas>) -> Div {
    div()
        .flex()
        .flex_col()
        .w(px(300.))
        .gap(Theme::get(cx).space.xs)
        .child(Label::new(name).muted())
        .child(body)
}

fn highlight_lines(text: &str) -> Vec<ColorSpan> {
    let heading: Hsla = rgb(0x78_a8_ff).into();
    let ok: Hsla = rgb(0x4c_ae_6a).into();
    let warn: Hsla = rgb(0xd9_a4_41).into();
    let note: Hsla = rgb(0xbd_bd_c3).into();
    let prefix_dim: Hsla = rgb(0x8a_8a_91).into();

    let mut spans = Vec::new();
    let mut offset = 0;
    for line in text.split('\n') {
        let end = offset + line.len();
        if line.starts_with('#') {
            spans.push(ColorSpan::new(offset..end, heading));
        } else if let Some(prefix_len) = prefix_length(line, "ok:") {
            spans.push(ColorSpan::new(offset..offset + prefix_len, ok));
            spans.push(ColorSpan::new(offset + prefix_len..end, ok));
        } else if let Some(prefix_len) = prefix_length(line, "warn:") {
            spans.push(ColorSpan::new(offset..offset + prefix_len, warn));
            spans.push(ColorSpan::new(offset + prefix_len..end, warn));
        } else if let Some(prefix_len) = prefix_length(line, "note:") {
            spans.push(ColorSpan::new(offset..offset + prefix_len, prefix_dim));
            spans.push(ColorSpan::new(offset + prefix_len..end, note));
        }
        offset = end + 1;
    }
    spans
}

fn prefix_length(line: &str, prefix: &str) -> Option<usize> {
    line.starts_with(prefix).then_some(prefix.len())
}
