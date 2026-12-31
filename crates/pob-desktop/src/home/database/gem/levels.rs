//! The level-by-level table of a gem, with stat-set column groups and horizontal scrolling when
//! the columns are wider than the pane.

use gpui::{AnyElement, Div, FontWeight, ScrollHandle, TextAlign, div, prelude::*, px, relative};
use pob_session::database::{ColumnGroup, LevelTable};
use rubigo::{ScrollArea, ScrollAxes, Scrollbar, Theme};

/// Tables narrower than this fit beside the gem card on wide windows; wider ones drop below for
/// full width.
const BESIDE_CARD_MAX_PX: f32 = 460.;
const LEVEL_COL_PX: f32 = 48.;
const REQ_LEVEL_COL_PX: f32 = 68.;
const CELL_PAD_PX: f32 = 16.;
const CHAR_PX: f32 = 8.2;
const HEADER_CHAR_PX: f32 = 7.4;

/// Whether `tables` need the full details width below the gem card.
pub(in crate::home::database) fn is_wide_level_tables(tables: &[LevelTable]) -> bool {
    tables.len() > 1
        || tables
            .iter()
            .any(|table| total_width(&column_widths(table)) > BESIDE_CARD_MAX_PX)
}

/// Renders one or more [`LevelTable`]s inside the gem's "Levels" section.
pub(in crate::home::database) fn render_gem_levels(
    tables: &[LevelTable],
    scrolls: &[ScrollHandle],
    theme: &Theme,
) -> AnyElement {
    let mut children = Vec::with_capacity(tables.len());
    for (index, table) in tables.iter().enumerate() {
        let scroll = scrolls.get(index);
        children.push(render_one_table(index, table, scroll, theme));
    }
    div()
        .flex()
        .flex_col()
        .gap(px(16.))
        .min_w_0()
        .children(children)
        .into_any_element()
}

fn render_one_table(
    index: usize,
    table: &LevelTable,
    scroll: Option<&ScrollHandle>,
    theme: &Theme,
) -> Div {
    let widths = column_widths(table);
    let total = total_width(&widths);
    let dividers = group_boundaries(&table.groups, table.columns.len());

    let title = table.title.as_ref().map(|name| {
        div()
            .debug_selector(move || format!("database-level-title-{index}"))
            .text_size(theme.text.compact)
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(theme.colors.text)
            .child(name.clone())
    });

    let group_row =
        (!table.groups.is_empty()).then(|| render_groups(&table.groups, &widths, theme));
    let header_row = render_headers(&table.columns, &widths, &dividers, theme);
    let data_rows = table
        .rows
        .iter()
        .enumerate()
        .map(|(row_index, cells)| render_data_row(row_index, cells, &widths, &dividers, theme));

    let content = div()
        .w_full()
        .min_w(px(total))
        .flex()
        .flex_col()
        .children(group_row)
        .child(header_row)
        .children(data_rows);

    let body = if let Some(handle) = scroll {
        div()
            .flex()
            .flex_col()
            .w_full()
            .min_w_0()
            .child(Scrollbar::horizontal(
                ("database-levels-scrollbar", index),
                handle,
            ))
            .child(
                div()
                    .scroll_area(("database-levels-x", index), ScrollAxes::Horizontal, handle)
                    .debug_selector(move || format!("database-level-table-{index}"))
                    .w_full()
                    .child(content),
            )
    } else {
        div()
            .debug_selector(move || format!("database-level-table-{index}"))
            .w_full()
            .min_w_0()
            .child(content)
    };

    div()
        .flex()
        .flex_col()
        .gap(px(6.))
        .min_w_0()
        .children(title)
        .child(body)
}

fn render_groups(groups: &[ColumnGroup], widths: &[f32], theme: &Theme) -> Div {
    let mut start = 0;
    let mut cells = Vec::with_capacity(groups.len());
    for (group_index, group) in groups.iter().enumerate() {
        let end = (start + group.columns).min(widths.len());
        let span_width: f32 = widths[start..end].iter().sum();
        start = end;
        let show_divider = group_index > 0;
        let label = group.label.clone().unwrap_or_default();
        cells.push(
            div()
                .debug_selector(move || format!("database-level-group-{group_index}"))
                .flex_basis(px(span_width))
                .flex_grow(span_width)
                .min_w(px(span_width))
                .px(px(8.))
                .py(px(4.))
                .text_size(theme.text.small)
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(theme.colors.text)
                .when(show_divider, |cell| {
                    cell.border_l_1().border_color(theme.colors.hairline)
                })
                .child(label),
        );
    }
    div()
        .flex()
        .items_end()
        .bg(theme.colors.surface)
        .border_b_1()
        .border_color(theme.colors.hairline)
        .children(cells)
}

fn render_headers(columns: &[String], widths: &[f32], dividers: &[bool], theme: &Theme) -> Div {
    let cells = columns.iter().zip(widths).zip(dividers).enumerate().map(
        |(index, ((name, &width), &divider))| {
            div()
                .debug_selector(move || format!("database-level-column-{index}"))
                .flex_basis(px(width))
                .flex_grow(width)
                .min_w(px(width))
                .px(px(8.))
                .py(px(5.))
                .text_size(theme.text.small)
                .line_height(relative(1.25))
                .text_color(theme.colors.text_muted)
                .text_align(TextAlign::Right)
                .when(divider, |cell| {
                    cell.border_l_1().border_color(theme.colors.hairline)
                })
                .child(name.clone())
        },
    );
    div()
        .flex()
        .items_end()
        .border_b_1()
        .border_color(theme.colors.hairline)
        .children(cells)
}

fn render_data_row(
    row_index: usize,
    cells: &[String],
    widths: &[f32],
    dividers: &[bool],
    theme: &Theme,
) -> Div {
    let rendered = cells.iter().zip(widths).zip(dividers).enumerate().map(
        |(col_index, ((value, &width), &divider))| {
            let is_empty = value.is_empty();
            let text = if is_empty {
                "\u{2014}".to_owned()
            } else {
                value.clone()
            };
            div()
                .flex_basis(px(width))
                .flex_grow(width)
                .min_w(px(width))
                .px(px(8.))
                .py(px(3.))
                .text_size(theme.text.compact)
                .text_align(TextAlign::Right)
                .whitespace_nowrap()
                .when(col_index == 0, |cell| {
                    cell.text_color(theme.colors.text_muted)
                })
                .when(is_empty, |cell| cell.text_color(theme.colors.text_dim))
                .when(divider, |cell| {
                    cell.border_l_1().border_color(theme.colors.hairline)
                })
                .child(text)
        },
    );
    div()
        .flex()
        .when(row_index % 2 == 1, |row| row.bg(theme.colors.surface))
        .children(rendered)
}

/// Marks the first column of each non-initial [`ColumnGroup`] so vertical dividers trace down the
/// table.
fn group_boundaries(groups: &[ColumnGroup], column_count: usize) -> Vec<bool> {
    let mut boundaries = vec![false; column_count];
    let mut offset = 0;
    for (index, group) in groups.iter().enumerate() {
        if index > 0 && offset < column_count {
            boundaries[offset] = true;
        }
        offset += group.columns;
    }
    boundaries
}

/// Computes a minimum width for every column so numbers never clip and long descriptions wrap
/// cleanly in 1 to 3 lines.
fn column_widths(table: &LevelTable) -> Vec<f32> {
    table
        .columns
        .iter()
        .enumerate()
        .map(|(col, name)| {
            if col == 0 {
                return LEVEL_COL_PX;
            }
            if name == "Required level" {
                return REQ_LEVEL_COL_PX;
            }
            let max_cell_chars = table
                .rows
                .iter()
                .filter_map(|row| row.get(col))
                .map(|cell| cell.chars().count())
                .max()
                .unwrap_or(0);
            let cell_px = (chars_px(max_cell_chars, CHAR_PX) + CELL_PAD_PX).max(64.);
            let header_chars = name.chars().count();
            let longest_word = name
                .split_whitespace()
                .map(|word| word.chars().count())
                .max()
                .unwrap_or(0);
            let word_px = chars_px(longest_word, HEADER_CHAR_PX) + CELL_PAD_PX;
            let header_px = match header_chars {
                0..=18 => (chars_px(header_chars, HEADER_CHAR_PX) + CELL_PAD_PX).min(120.),
                19..=40 => 136.,
                41..=75 => 184.,
                _ => 224.,
            };
            cell_px.max(header_px).max(word_px)
        })
        .collect()
}

fn total_width(widths: &[f32]) -> f32 {
    widths.iter().sum()
}

fn chars_px(count: usize, per_char: f32) -> f32 {
    #[expect(
        clippy::cast_precision_loss,
        reason = "column text lengths are small UI counts"
    )]
    let count = count as f32;
    count * per_char
}
