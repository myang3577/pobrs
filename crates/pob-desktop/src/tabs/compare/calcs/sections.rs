//! The section cards of the Calcs comparison: each part with the summary of both builds, and the
//! rows with the value of the active build, then the compared build.

use gpui::{AnyElement, ClickEvent, Context, Div, MouseButton, div, prelude::*, px};
use pob_build::TextSpan;
use pob_session::views::compare::calcs::{
    CompareCalcRow, CompareCalcSection, CompareCalcSubSection,
};
use rubigo::Theme;

use super::CompareCalcs;
use super::focus::FocusKey;
use crate::tabs::calcs::card::{
    LABEL_COLUMN_WIDTH, TABLE_TEXT_SIZE, card_title, row_heading, table_cell,
};
use crate::tabs::calcs::cells::active_outline;
use crate::widgets::breakdown::render_text_spans;
use crate::widgets::colors;

/// The text of a build without the row.
const NO_VALUE: &str = "-";

fn value_cell(spans: Option<&Vec<TextSpan>>, theme: &Theme) -> Div {
    let cell = table_cell(0.0)
        .flex_1()
        .w_auto()
        .min_w_0()
        .border_l_1()
        .border_color(colors::border());
    match spans {
        Some(spans) => cell.child(render_text_spans(spans, theme.colors.text, theme)),
        None => cell.text_color(theme.colors.text_muted).child(NO_VALUE),
    }
}

impl CompareCalcs {
    /// The cards of `sections`.
    pub(super) fn render_sections(
        &self,
        sections: &[CompareCalcSection],
        cx: &Context<Self>,
    ) -> impl IntoElement {
        let theme = Theme::get(cx);
        div()
            .flex()
            .flex_col()
            .gap(px(12.))
            .children(sections.iter().map(|section| {
                div()
                    .flex()
                    .flex_col()
                    .px(px(10.))
                    .py(px(8.))
                    .bg(theme.colors.surface)
                    .overflow_hidden()
                    .rounded(theme.border.panel_radius)
                    .border(theme.border.width)
                    .border_color(theme.colors.hairline)
                    .text_size(px(TABLE_TEXT_SIZE))
                    .line_height(gpui::relative(theme.text.line_height))
                    .children(
                        section
                            .sub_sections
                            .iter()
                            .map(|sub| self.render_sub_section(&section.id, sub, cx)),
                    )
            }))
    }

    fn render_sub_section(
        &self,
        section: &str,
        sub: &CompareCalcSubSection,
        cx: &Context<Self>,
    ) -> Div {
        let theme = Theme::get(cx);
        let has_extra = !sub.primary_extra.is_empty() || !sub.compared_extra.is_empty();
        let muted = theme.colors.text_muted;
        let heading = div()
            .flex()
            .items_baseline()
            .gap(px(4.))
            .child(card_title(&sub.label, theme.colors.accent))
            .when(has_extra, |heading| {
                heading.child(
                    div()
                        .flex()
                        .text_color(muted)
                        .child(render_text_spans(&sub.primary_extra, muted, theme))
                        .child("\u{a0}|\u{a0}")
                        .child(render_text_spans(&sub.compared_extra, muted, theme)),
                )
            });
        div()
            .flex()
            .flex_col()
            .child(heading)
            .children(sub.rows.iter().map(|row| {
                let id = format!("compare-calcs-row-{section}-{}-{}", sub.label, row.label);
                self.render_row(id, row, cx)
            }))
    }

    fn render_row(&self, id: String, row: &CompareCalcRow, cx: &Context<Self>) -> AnyElement {
        let theme = Theme::get(cx);
        let color = colors::tone_color(row.color.as_deref(), theme.colors.text_muted);
        let pinned = self.pinned.as_ref().is_some_and(|pinned| pinned.is(row));
        let (hover, click, key) = (row.clone(), row.clone(), row.clone());
        let selector = id.clone();
        let line = div()
            .id(gpui::ElementId::Name(id.into()))
            .debug_selector(|| selector)
            .relative()
            .flex()
            .child(row_heading(row.label.clone(), color, LABEL_COLUMN_WIDTH))
            .child(value_cell(row.primary.as_ref(), theme))
            .child(value_cell(row.compared.as_ref(), theme))
            .children(active_outline(pinned));
        let line = match FocusKey::row(&row.label, row.cell_id.as_deref()) {
            Some(key) => self.focus.track(&key, line, cx).0,
            None => line,
        };
        line.on_hover(cx.listener(move |view, hovered: &bool, _, cx| {
            view.hover_row(&hover, *hovered, cx);
        }))
        .on_mouse_down(
            MouseButton::Left,
            cx.listener(move |view, _, _, cx| {
                cx.stop_propagation();
                view.click_row(Some(&click), cx);
            }),
        )
        // The mouse pins on the press; Enter and Space on the focused row pin on the click.
        .on_click(cx.listener(move |view, event: &ClickEvent, _, cx| {
            if event.is_keyboard() {
                view.click_row(Some(&key), cx);
            }
        }))
        .into_any_element()
    }
}
