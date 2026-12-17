//! The stats of both builds under their names, in upstream's spacer blocks (`.compare-stats`).

use gpui::{App, Div, FontWeight, Hsla, IntoElement, SharedString, div, prelude::*, px};
use pob_workbench::BuildView;
use pob_workbench::views::DeltaDirection;
use pob_workbench::views::compare::primary_label;
use pob_workbench::views::compare::summary::{SummaryRow, summary_blocks};
use rubigo::Theme;

use crate::widgets::colors;

/// Widths of the Stat, the two build, and the Difference columns.
const COLUMNS: [f32; 4] = [190., 130., 130., 170.];
/// Padding of a cell (`0.1rem 0.6rem`).
const CELL_X: f32 = 9.6;
const CELL_Y: f32 = 1.6;
/// Space above the first row of each block after the first (`0.6rem`).
const BLOCK_GAP: f32 = 9.6;

/// A cell of the table. Values align right with tabular figures.
pub(super) fn cell(width: f32, text: impl Into<SharedString>, right: bool) -> Div {
    div()
        .w(px(width))
        .flex_none()
        .px(px(CELL_X))
        .py(px(CELL_Y))
        .overflow_hidden()
        .whitespace_nowrap()
        .when(right, |cell| cell.flex().justify_end())
        .child(text.into())
}

/// The header row of a table, with the line under it.
pub(super) fn header_row() -> Div {
    div()
        .flex()
        .border_b_1()
        .border_color(colors::border())
        .font_weight(FontWeight::BOLD)
}

/// The colour of a change: better green, worse red, and a move without a size in the text colour.
pub(super) fn change_color(direction: DeltaDirection, theme: &Theme) -> Hsla {
    match direction {
        DeltaDirection::Positive => colors::ok(),
        DeltaDirection::Negative => colors::danger(),
        DeltaDirection::Neutral => theme.colors.text,
    }
}

fn render_row(row: &SummaryRow, first_of_block: bool, theme: &Theme) -> Div {
    let [stat, own, other, change] = COLUMNS;
    let (change_text, change_color) = row.change.as_ref().map_or_else(
        || (String::new(), theme.colors.text),
        |delta| (delta.text.clone(), change_color(delta.direction, theme)),
    );
    div()
        .flex()
        .when(first_of_block, |row| row.pt(px(BLOCK_GAP)))
        .child(
            cell(stat, row.label.clone(), false)
                .font_weight(FontWeight::BOLD)
                .text_color(colors::tone_color(row.color.as_deref(), theme.colors.text)),
        )
        .child(cell(own, row.primary_text.clone(), true))
        .child(cell(other, row.compared_text.clone(), true).text_color(theme.colors.accent))
        .child(cell(change, change_text, false).text_color(change_color))
}

/// The table of the stats of both builds.
pub(super) fn render(
    primary: &BuildView,
    compared: &BuildView,
    compared_label: &str,
    cx: &App,
) -> impl IntoElement {
    let theme = Theme::get(cx);
    let [stat, own, other, change] = COLUMNS;
    let blocks = summary_blocks(primary, compared);
    div()
        .flex()
        .flex_col()
        .flex_none()
        .debug_selector(|| "compare-stats".to_owned())
        .child(
            header_row()
                .child(cell(stat, "Stat", false))
                .child(cell(own, primary_label(primary), false).text_color(colors::ok()))
                .child(
                    cell(other, compared_label.to_owned(), false).text_color(theme.colors.accent),
                )
                .child(cell(change, "Difference", false)),
        )
        .children(blocks.iter().enumerate().flat_map(|(index, block)| {
            block
                .iter()
                .enumerate()
                .map(move |(row_index, row)| render_row(row, index > 0 && row_index == 0, theme))
        }))
}
