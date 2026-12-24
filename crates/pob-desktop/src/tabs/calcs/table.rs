//! The rows of a part of a section card: rows of a label and a value, or, in a wide card, a table
//! with a column for each damage type and tiles with a large value for the rows with one value.

use gpui::{AnyElement, Context, Div, FontWeight, Hsla, SharedString, div, prelude::*, px};
use pob_build::{CalcCellView, CalcRowView, CalcSectionView, CalcSubSectionView};
use rubigo::Theme;

use super::card::{CardCells, CardContext, value_text};
use super::cells::{active_outline, breakdown_button};
use crate::widgets::breakdown::{bounds_probe, plain_text};
use crate::widgets::colors;

const TABLE_LABEL_WIDTH: f32 = 128.0;
const TILE_WIDTH: f32 = 128.0;
const MAX_TILE_WIDTH: f32 = 260.0;
const TILE_TEXT_SIZE: f32 = 17.0;

/// Renders the rows `shown` of `sub`: the tiles, then the table. `text` is the default color of the
/// values.
pub(super) fn render_rows<V: 'static>(
    section: &CalcSectionView,
    sub: &CalcSubSectionView,
    shown: &[usize],
    text: Hsla,
    context: &CardContext<'_>,
    cells: CardCells<'_, V>,
    cx: &Context<V>,
) -> Vec<Div> {
    let columns = sub.rows.iter().map(|row| row.cells.len()).max();
    let columns = columns.unwrap_or_default();
    let is_tile =
        |row: &CalcRowView| section.width > 1 && row.cells.len() == 1 && row.label.is_some();
    let rows = shown.iter().filter_map(|&index| {
        let row = sub.rows.get(index)?;
        Some(RowParts {
            id: format!("{}-{}-{}-{index}", context.id_prefix, section.id, sub.id),
            row,
            flashed: context.is_flashed(&section.id, sub, index),
            text,
            context,
            cells,
        })
    });
    let (tiles, rows): (Vec<_>, Vec<_>) = rows.partition(|parts| is_tile(parts.row));
    let tiles = (!tiles.is_empty()).then(|| {
        div()
            .flex()
            .flex_wrap()
            .gap(px(6.))
            .pb(px(6.))
            .children(tiles.iter().map(|parts| parts.tile(cx)))
    });
    let rows = (!rows.is_empty()).then(|| {
        div()
            .flex()
            .flex_col()
            .children(rows.iter().map(|parts| match &parts.row.label {
                Some(_) if columns <= 1 => parts.line(cx),
                _ => parts.table_row(columns, cx),
            }))
    });
    tiles.into_iter().chain(rows).collect()
}

/// A row and what its elements need.
struct RowParts<'a, V> {
    id: String,
    row: &'a CalcRowView,
    /// Whether the row has the outlined stat.
    flashed: bool,
    text: Hsla,
    context: &'a CardContext<'a>,
    cells: CardCells<'a, V>,
}

impl<V: 'static> RowParts<'_, V> {
    fn label(&self, theme: &Theme) -> Div {
        let label = self.row.label.clone().unwrap_or_default();
        let color = self.row.color.as_deref().map_or_else(
            || self.context.label_color(&label, theme.colors.text_muted),
            |tone| colors::tone_color(Some(tone), theme.colors.text_muted),
        );
        div().min_w_0().text_color(color).child(label)
    }

    /// The outline of the stat, and the probe that lets the page scroll to it.
    fn flash(&self, theme: &Theme) -> Vec<AnyElement> {
        let outline = div()
            .debug_selector(|| "calcs-stat-flash".to_owned())
            .absolute()
            .inset_0()
            .border_2()
            .border_color(theme.colors.accent)
            .rounded(theme.border.radius)
            .bg(theme.colors.accent.opacity(0.18))
            .into_any_element();
        let probe = self.context.flash_probe.clone();
        let probe =
            probe.map(|probe| bounds_probe(move |bounds, cx| probe(bounds, cx)).into_any_element());
        [outline].into_iter().chain(probe).collect()
    }

    /// The outline of the row, unless one cell of it has the outline.
    fn row_flash(&self, theme: &Theme) -> Vec<AnyElement> {
        let names_cell = self.context.flash.is_some_and(|flash| flash.cell.is_some());
        if self.flashed && !names_cell {
            self.flash(theme)
        } else {
            Vec::new()
        }
    }

    /// The value of cell `index`, which opens its breakdown, over `below`.
    fn value(
        &self,
        index: usize,
        cell: &CalcCellView,
        value: Div,
        below: Option<Div>,
        cx: &Context<V>,
    ) -> Div {
        let theme = Theme::get(cx);
        let content = div()
            .px(px(6.))
            .py(px(3.))
            .min_h(px(24.))
            .child(value)
            .children(below);
        let base = div().relative().min_w_0();
        let Some(id) = cell.id.as_deref().filter(|_| self.row.label.is_some()) else {
            return base.child(content);
        };
        let hover = theme.colors.raised;
        let content = content
            .rounded(theme.border.radius)
            .hover(move |style| style.bg(hover));
        let flashed = self.flashed
            && self
                .context
                .flash
                .is_some_and(|flash| flash.cell.as_deref() == Some(id));
        base.child(breakdown_button(
            SharedString::from(format!("{}-{index}", self.id)),
            id,
            content,
            plain_text(&cell.text),
            self.cells.focus,
            cx,
            self.cells.get,
        ))
        .children(active_outline(self.cells.focus.is_active(id)))
        .when(flashed, |base| base.children(self.flash(theme)))
    }

    /// A row of a label and a value.
    fn line(&self, cx: &Context<V>) -> Div {
        let theme = Theme::get(cx);
        div()
            .relative()
            .flex()
            .items_center()
            .border_t_1()
            .border_color(theme.colors.hairline)
            .child(
                self.label(theme)
                    .flex_basis(gpui::relative(0.5))
                    .flex_none(),
            )
            .children(self.row.cells.first().map(|cell| {
                let value = value_text(&cell.text, self.text)
                    .justify_end()
                    .text_right()
                    .font_weight(FontWeight::MEDIUM);
                self.value(0, cell, value, None, cx).flex_1()
            }))
            .children(self.row_flash(theme))
    }

    /// A row of a table. The row without a label has the headings of the columns.
    fn table_row(&self, columns: usize, cx: &Context<V>) -> Div {
        let theme = Theme::get(cx);
        let heading = self.row.label.is_none();
        let color = if heading {
            theme.colors.text_muted
        } else {
            self.text
        };
        let cells = (0..columns).map(|index| {
            let Some(cell) = self.row.cells.get(index) else {
                return div().flex_1();
            };
            let mut spans = cell.text.clone();
            if let Some(last) = spans.last_mut().filter(|_| heading) {
                last.text = last.text.trim_end_matches(':').to_owned();
            }
            let value = value_text(&spans, color).justify_end().text_right();
            self.value(index, cell, value, None, cx).flex_1()
        });
        div()
            .relative()
            .flex()
            .items_center()
            .when(!heading, |row| {
                row.border_t_1().border_color(theme.colors.hairline)
            })
            .when(heading, |row| row.text_size(theme.text.small))
            .child(self.label(theme).w(px(TABLE_LABEL_WIDTH)).flex_none())
            .children(cells)
            .children(self.row_flash(theme))
    }

    /// A large value above its label.
    fn tile(&self, cx: &Context<V>) -> Div {
        let theme = Theme::get(cx);
        div()
            .relative()
            .flex_basis(px(TILE_WIDTH))
            .flex_grow(1.)
            .max_w(px(MAX_TILE_WIDTH))
            .rounded(theme.border.radius)
            .bg(theme.colors.background)
            .children(self.row.cells.first().map(|cell| {
                let value = value_text(&cell.text, self.text)
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_size(px(TILE_TEXT_SIZE));
                let label = self.label(theme).text_size(theme.text.small);
                self.value(0, cell, value, Some(label), cx)
            }))
            .children(self.row_flash(theme))
    }
}
