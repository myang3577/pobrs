//! A section card of the Calcs tab (`CalcSectionControl.lua`): a header per sub-section with the
//! `-`/`+` toggle (and the `^` pop-out on the first header of a grid card), and a table of rows.
//! Collapsing the first header hides the whole card below it.

use std::collections::HashMap;
use std::rc::Rc;

use gpui::{
    AnyElement, App, Bounds, ClickEvent, Context, Div, Entity, FontWeight, Hsla, Pixels, Role,
    SharedString, Stateful, Window, div, prelude::*, px,
};
use pob_build::{CalcCellView, CalcRowView, CalcSectionView, CalcSubSectionView};
use pob_format::search::SearchQuery;
use pob_session::views::calcs_tab::{
    heading_matches_search, label_matches_search, section_width_px,
};
use rubigo::{FocusableRow, TextTooltip, Theme};

use super::cells::{CellFocus, active_outline, breakdown_button, search_match_color};
use super::overlays::CalcsOverlays;
use super::switcher::occurrence;
use crate::dialogs::quick_switcher::CalcStat;
use crate::widgets::breakdown::{bounds_probe, render_text_spans};
use crate::widgets::colors;

/// Width in pixels of the label column.
pub(crate) const LABEL_COLUMN_WIDTH: f32 = 134.0;
/// Text size of the tables.
pub(crate) const TABLE_TEXT_SIZE: f32 = 12.8;
const HEADING_TEXT_SIZE: f32 = 13.6;
const MIN_VALUE_COLUMN: f32 = 60.0;
const BORDER_PAD: f32 = 136.0;

/// Collapsed state of sub-sections that the user changed, by section and sub-section id.
pub(super) type CollapseOverrides = HashMap<(String, String), bool>;

/// Called with the window bounds of the card to pop it out.
pub(super) type PopOut = Rc<dyn Fn(Bounds<Pixels>, &mut Window, &mut App)>;

/// Called with the window bounds of the outlined stat at each paint.
pub(super) type StatProbe = Rc<dyn Fn(Bounds<Pixels>, &mut App)>;

/// What a card needs besides its section.
pub(super) struct CardContext<'a> {
    /// Prefix of the element ids, unique for the grid and each overlay.
    pub(super) id_prefix: &'a str,
    /// Text of the search. Overlays show no match.
    pub(super) search: &'a SearchQuery,
    /// Whether the card is in a popped-out overlay.
    pub(super) in_overlay: bool,
    /// Owner of the collapse overrides.
    pub(super) overlays: &'a Entity<CalcsOverlays>,
    /// Collapse overrides.
    pub(super) collapse: &'a CollapseOverrides,
    /// Pops the card out, for a grid card.
    pub(super) pop_out: Option<PopOut>,
    /// The stat that the quick switcher went to, which has an outline.
    pub(super) flash: Option<&'a CalcStat>,
    /// Gets the bounds of the outlined stat, while the grid scrolls to it.
    pub(super) flash_probe: Option<StatProbe>,
}

impl CardContext<'_> {
    fn collapsed(&self, section: &str, sub: &CalcSubSectionView) -> bool {
        self.collapse
            .get(&(section.to_owned(), sub.id.clone()))
            .copied()
            .unwrap_or(sub.collapsed)
    }

    /// Whether row `index` of `sub` is the outlined stat.
    fn is_flashed(&self, section: &str, sub: &CalcSubSectionView, index: usize) -> bool {
        self.flash.is_some_and(|stat| {
            stat.section == section
                && stat.sub_section == sub.id
                && sub.rows.get(index).and_then(|row| row.label.as_ref()) == Some(&stat.label)
                && occurrence(&sub.rows, index) == stat.occurrence
        })
    }

    fn label_color(&self, label: &str, fallback: Hsla) -> Hsla {
        if label_matches_search(label, self.search, self.in_overlay) {
            search_match_color()
        } else {
            fallback
        }
    }
}

/// The 16 by 16 text button of a header (`-`, `+`, `^`, `×`) with its accessible `label`.
pub(super) fn header_button(
    id: impl Into<SharedString>,
    glyph: &'static str,
    label: impl Into<SharedString>,
    theme: &Theme,
) -> Stateful<Div> {
    let id: SharedString = id.into();
    let selector = id.to_string();
    div()
        .id(id)
        .debug_selector(|| selector)
        .role(Role::Button)
        .aria_label(label)
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .size(px(16.))
        .text_size(px(12.))
        .text_color(theme.controls.button.text.normal)
        .focusable_row(theme)
        .cursor_pointer()
        .hover(|style| {
            style
                .text_color(gpui::white())
                .bg(theme.controls.button.bg.hover)
        })
        .child(glyph)
}

/// The accessible label of the collapse toggle of `title`.
pub(super) fn toggle_label(collapsed: bool, title: &str) -> String {
    if collapsed {
        format!("Expand {title}")
    } else {
        format!("Collapse {title}")
    }
}

/// The header row of a card part: the bold label, the summary, and the action buttons.
pub(super) fn card_header(heading: Div, actions: Vec<AnyElement>) -> Div {
    div()
        .flex()
        .items_center()
        .justify_between()
        .gap(px(4.))
        .min_h(px(23.))
        .pl(px(4.))
        .pr(px(3.))
        .py(px(2.))
        .border_b_1()
        .border_color(colors::border())
        .child(heading)
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(3.))
                .flex_none()
                .children(actions),
        )
}

/// The bold title of a card part, in `color`.
pub(crate) fn card_title(label: &str, color: Hsla) -> Div {
    div()
        .text_size(px(HEADING_TEXT_SIZE))
        .font_weight(FontWeight::BOLD)
        .text_color(color)
        .whitespace_nowrap()
        .child(format!("{label}:"))
}

/// The frame of a card.
pub(crate) fn card_frame(width: Pixels, theme: &Theme) -> Div {
    div()
        .flex()
        .flex_col()
        .w(width)
        .overflow_hidden()
        .bg(theme.colors.surface)
        .border_1()
        .border_color(colors::border())
        .text_size(px(TABLE_TEXT_SIZE))
        .line_height(gpui::relative(theme.text.line_height))
}

/// The open breakdown of a view `V` that shows cards, and how to reach it from `V`.
pub(super) struct CardCells<'a, V> {
    /// The open breakdown.
    pub(super) focus: &'a CellFocus,
    /// Reaches the open breakdown from the view.
    pub(super) get: fn(&mut V) -> &mut CellFocus,
}

impl<V> Clone for CardCells<'_, V> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<V> Copy for CardCells<'_, V> {}

/// Renders the card of `section`.
pub(super) fn render_section_card<V: 'static>(
    section: &CalcSectionView,
    context: &CardContext<'_>,
    cells: CardCells<'_, V>,
    cx: &Context<V>,
) -> Div {
    let theme = Theme::get(cx);
    let width = section_width_px(section.width);
    let first_collapsed = section
        .sub_sections
        .first()
        .is_some_and(|sub| context.collapsed(&section.id, sub));
    let shown = if first_collapsed {
        1
    } else {
        section.sub_sections.len()
    };
    // The section color is the default color of the values of the card.
    let text = colors::tone_color(Some(&section.color), theme.colors.text);
    card_frame(px(width), theme).text_color(text).children(
        section
            .sub_sections
            .iter()
            .take(shown)
            .enumerate()
            .map(|(index, sub)| {
                let collapsed = context.collapsed(&section.id, sub);
                let column = sub.col_width.map_or_else(
                    || (width - BORDER_PAD).max(MIN_VALUE_COLUMN),
                    |width| u16::try_from(width).map_or(f32::from(u16::MAX), f32::from),
                );
                div()
                    .when(index > 0, |part| {
                        part.border_t_1().border_color(colors::border())
                    })
                    .child(sub_header(section, sub, index, collapsed, context, theme))
                    .when(!collapsed && !sub.rows.is_empty(), |part| {
                        let style = TableStyle::new(width - 2.0, column, sub, text);
                        part.child(render_table(&section.id, sub, style, context, cells, cx))
                    })
            }),
    )
}

fn sub_header(
    section: &CalcSectionView,
    sub: &CalcSubSectionView,
    index: usize,
    collapsed: bool,
    context: &CardContext<'_>,
    theme: &Theme,
) -> Div {
    let prefix = format!("{}-{}-{}", context.id_prefix, section.id, sub.id);
    let mut actions = Vec::new();
    if let Some(pop_out) = context.pop_out.clone().filter(|_| index == 0) {
        let probe = Rc::new(std::cell::Cell::new(Bounds::default()));
        let read = Rc::clone(&probe);
        let tip = SharedString::from(format!("Pop out {}", sub.label));
        actions.push(
            header_button(format!("{prefix}-pop-out"), "^", tip.clone(), theme)
                .tooltip(move |_, cx| cx.new(|_| TextTooltip(tip.clone())).into())
                .on_click(move |_: &ClickEvent, window, cx| pop_out(read.get(), window, cx))
                .child(bounds_probe(move |area, _| probe.set(area)))
                .into_any_element(),
        );
    }
    let (overlays, section_id, sub_id) =
        (context.overlays.clone(), section.id.clone(), sub.id.clone());
    actions.push(
        header_button(
            format!("{prefix}-toggle"),
            if collapsed { "+" } else { "-" },
            toggle_label(collapsed, &sub.label),
            theme,
        )
        .on_click(move |_, _, cx| {
            overlays.update(cx, |overlays, cx| {
                overlays.set_collapsed(&section_id, &sub_id, !collapsed, cx);
            });
        })
        .into_any_element(),
    );
    let title_color = if heading_matches_search(
        &section.sub_sections,
        index,
        context.search,
        collapsed,
        context.in_overlay,
    ) {
        search_match_color()
    } else {
        theme.colors.accent
    };
    let heading = div()
        .flex()
        .items_baseline()
        .gap(px(6.))
        .min_w_0()
        .child(card_title(&sub.label, title_color))
        .when(!sub.extra.is_empty(), |heading| {
            heading.child(
                div()
                    .text_size(px(TABLE_TEXT_SIZE))
                    .text_color(theme.colors.text_muted)
                    .child(render_text_spans(
                        &sub.extra,
                        theme.colors.text_muted,
                        theme,
                    )),
            )
        });
    card_header(heading, actions)
}

/// Pixel widths of the label and value columns of a table, and the color of its values. Columns
/// narrower than the card grow to fill it.
#[derive(Clone, Copy)]
struct TableStyle {
    label: f32,
    value: f32,
    text: Hsla,
}

impl TableStyle {
    fn new(inner: f32, column: f32, sub: &CalcSubSectionView, text: Hsla) -> Self {
        let count = sub
            .rows
            .iter()
            .map(|row| row.cells.len())
            .max()
            .unwrap_or(1)
            .max(1);
        let count = u16::try_from(count).map_or(f32::from(u16::MAX), f32::from);
        let total = count.mul_add(column, LABEL_COLUMN_WIDTH);
        let scale = if total < inner { inner / total } else { 1.0 };
        Self {
            label: LABEL_COLUMN_WIDTH * scale,
            value: column * scale,
            text,
        }
    }
}

/// A table cell: 1 px by 4 px padding and a bottom line.
pub(crate) fn table_cell(width: f32) -> Div {
    div()
        .relative()
        .flex_none()
        .w(px(width))
        .px(px(4.))
        .py(px(1.))
        .overflow_hidden()
        .border_b_1()
        .border_color(colors::border())
}

/// The label cell of a row, right-aligned in `color`.
pub(crate) fn row_label(label: &str, color: Hsla, width: f32) -> Div {
    row_heading(format!("{label}:"), color, width)
}

/// The right-aligned heading cell of a row with the text `text` as it is.
pub(crate) fn row_heading(text: impl Into<SharedString>, color: Hsla, width: f32) -> Div {
    table_cell(width)
        .flex()
        .justify_end()
        .text_color(color)
        .child(text.into())
}

fn render_table<V: 'static>(
    section_id: &str,
    sub: &CalcSubSectionView,
    widths: TableStyle,
    context: &CardContext<'_>,
    cells: CardCells<'_, V>,
    cx: &Context<V>,
) -> Div {
    let theme = Theme::get(cx);
    div()
        .flex()
        .flex_col()
        .children(sub.rows.iter().enumerate().map(|(row_index, row)| {
            let prefix = format!("{}-{section_id}-{}-{row_index}", context.id_prefix, sub.id);
            let label = row.label.as_deref().map_or_else(
                || table_cell(widths.label),
                |label| {
                    let color = row.color.as_deref().map_or_else(
                        || context.label_color(label, theme.colors.text_muted),
                        |tone| colors::tone_color(Some(tone), theme.colors.text_muted),
                    );
                    row_label(label, color, widths.label)
                },
            );
            let flashed = context.is_flashed(section_id, sub, row_index);
            div()
                .flex()
                .child(label)
                .children(row.cells.iter().enumerate().map(|(index, cell)| {
                    render_value(&format!("{prefix}-{index}"), row, cell, widths, cells, cx)
                }))
                .when(flashed, |row| {
                    row.relative().child(flash_outline(theme)).children(
                        context
                            .flash_probe
                            .clone()
                            .map(|probe| bounds_probe(move |bounds, cx| probe(bounds, cx))),
                    )
                })
        }))
}

/// The outline of the stat that the quick switcher went to.
fn flash_outline(theme: &Theme) -> Div {
    div()
        .debug_selector(|| "calcs-stat-flash".to_owned())
        .absolute()
        .inset_0()
        .border_2()
        .border_color(theme.colors.accent)
        .bg(theme.colors.accent.opacity(0.18))
}

fn render_value<V: 'static>(
    id: &str,
    row: &CalcRowView,
    cell: &CalcCellView,
    style: TableStyle,
    cells: CardCells<'_, V>,
    cx: &Context<V>,
) -> Div {
    let theme = Theme::get(cx);
    let text = render_text_spans(&cell.text, style.text, theme);
    let base = table_cell(style.value).when(row.label.is_some(), |cell| {
        cell.border_l_1().border_color(colors::border())
    });
    match &cell.id {
        Some(cell_id) if row.label.is_some() => base
            .child(breakdown_button(
                SharedString::from(id.to_owned()),
                cell_id,
                text,
                cell.text.iter().map(|span| span.text.as_str()).collect(),
                cells.focus,
                cx,
                cells.get,
            ))
            .children(active_outline(cells.focus.is_active(cell_id))),
        _ => base.child(text),
    }
}
