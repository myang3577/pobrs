//! The stats of both builds under their names, in upstream's spacer blocks (`.compare-stats`).

use gpui::{App, Div, FontWeight, Hsla, IntoElement, SharedString, div, prelude::*, px};
use pob_workbench::BuildView;
use pob_workbench::views::DeltaDirection;
use pob_workbench::views::compare::primary_label;
use pob_workbench::views::compare::summary::{SummaryRow, summary_blocks};
use rubigo::Theme;

use crate::widgets::colors;

/// Text size and line height of the tables (`14px`).
pub(super) const TEXT_SIZE: f32 = 14.;
pub(super) const LINE_HEIGHT: f32 = 16.;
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

/// One cell of a column of the table: the text, its colour, and whether a block starts there.
struct Cell {
    text: SharedString,
    color: Hsla,
    block_start: bool,
}

/// A column of the table. A browser sizes a column to its widest cell; laying out the table by
/// columns does the same, and every row has the same height.
fn column(header: Div, cells: Vec<Cell>, right: bool, bold: bool) -> Div {
    div()
        .flex()
        .flex_col()
        .flex_none()
        .child(header)
        .children(cells.into_iter().map(|cell| {
            div()
                .when(cell.block_start, |gap| gap.pt(px(BLOCK_GAP)))
                .child(
                    div()
                        .px(px(CELL_X))
                        .py(px(CELL_Y))
                        .border_b_1()
                        .border_color(colors::border())
                        .whitespace_nowrap()
                        .when(right, |cell| cell.flex().justify_end())
                        .when(bold, |cell| cell.font_weight(FontWeight::BOLD))
                        .text_color(cell.color)
                        .child(cell.text),
                )
        }))
}

fn header(text: impl Into<SharedString>, color: Hsla) -> Div {
    div()
        .px(px(CELL_X))
        .py(px(CELL_Y))
        .border_b_1()
        .border_color(colors::border())
        .whitespace_nowrap()
        .font_weight(FontWeight::BOLD)
        .text_color(color)
        .child(text.into())
}

/// The table of the stats of both builds.
pub(super) fn render(
    primary: &BuildView,
    compared: &BuildView,
    compared_label: &str,
    cx: &App,
) -> impl IntoElement {
    let theme = Theme::get(cx);
    let blocks = summary_blocks(primary, compared);
    let rows: Vec<(bool, &SummaryRow)> = blocks
        .iter()
        .enumerate()
        .flat_map(|(index, block)| {
            block
                .iter()
                .enumerate()
                .map(move |(row_index, row)| (index > 0 && row_index == 0, row))
        })
        .collect();
    let cells = |pick: &dyn Fn(&SummaryRow) -> (SharedString, Hsla)| {
        rows.iter()
            .map(|(block_start, row)| {
                let (text, color) = pick(row);
                Cell {
                    text,
                    color,
                    block_start: *block_start,
                }
            })
            .collect::<Vec<_>>()
    };
    let text = theme.colors.text;
    let accent = theme.colors.accent;
    div()
        .flex()
        .flex_none()
        .text_size(px(TEXT_SIZE))
        .line_height(px(LINE_HEIGHT))
        .debug_selector(|| "compare-stats".to_owned())
        .child(column(
            header("Stat", text),
            cells(&|row| {
                let color = colors::tone_color(row.color.as_deref(), text);
                (row.label.clone().into(), color)
            }),
            false,
            true,
        ))
        .child(column(
            header(primary_label(primary), colors::ok()),
            cells(&|row| (row.primary_text.clone().into(), text)),
            true,
            false,
        ))
        .child(column(
            header(compared_label.to_owned(), accent),
            cells(&|row| (row.compared_text.clone().into(), accent)),
            true,
            false,
        ))
        .child(column(
            header("Difference", text),
            cells(&|row| {
                row.change.as_ref().map_or_else(
                    || (SharedString::default(), text),
                    |change| {
                        (
                            change.text.clone().into(),
                            change_color(change.direction, theme),
                        )
                    },
                )
            }),
            true,
            false,
        ))
}
