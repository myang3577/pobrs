//! Renders [`pob_build::CellBreakdownView`] text lines, area pictures, and modifier tables
//! (`CalcBreakdownControl.lua`).

pub mod art;
#[cfg(test)]
mod keywords_tests;

use std::cell::Cell;
use std::rc::Rc;

use gpui::{
    App, Bounds, Div, ElementId, FontWeight, HighlightStyle, HoverListenerMode, Hsla, MouseButton,
    Pixels, SharedString, StyledText, TextRun, Window, canvas, div, prelude::*, px, rgb,
};
use pob_build::{
    BreakdownCellTooltip, BreakdownCellView, BreakdownColumnView, BreakdownTableView,
    BreakdownView, CellBreakdownPart, CellBreakdownView, TextSpan,
};
use rubigo::Theme;

use self::art::{BreakdownArt, render_radius};
use super::colors;
use super::keywords::KeywordText;

/// Text size of breakdown lines (the 14 px body text).
pub const BREAKDOWN_TEXT_SIZE: f32 = 14.0;
const TABLE_TEXT_SIZE: f32 = 13.6;
const TABLE_CELL_X: f32 = 7.2;
const TABLE_CELL_Y: f32 = 3.2;

/// A pointed breakdown table cell that has a tooltip.
#[derive(Debug, Clone, PartialEq)]
pub struct CellTooltipHover {
    /// What the tooltip shows.
    pub tooltip: BreakdownCellTooltip,
    /// Window bounds of the cell.
    pub bounds: Bounds<Pixels>,
}

/// Called with the pointed table cell that has a tooltip, or `None` when the pointer leaves it.
pub type CellTooltipListener = Rc<dyn Fn(Option<CellTooltipHover>, &mut Window, &mut App)>;

/// Called when a passive node cell in a breakdown table is clicked.
pub type PassiveNodeClickListener = Rc<dyn Fn(u32, &mut Window, &mut App)>;

/// How a breakdown renders: the art of its area pictures, and the listeners of its cell tooltips
/// and clicks.
#[derive(Clone, Default)]
pub struct BreakdownOptions {
    /// Images of the area picture.
    pub art: BreakdownArt,
    /// Listener of the table cells with a tooltip. Without it, cells show no tooltip.
    pub on_cell_tooltip: Option<CellTooltipListener>,
    /// Listener called when a passive-node source cell is clicked.
    pub on_passive_node_click: Option<PassiveNodeClickListener>,
}

/// Renders the title and the parts of a [`CellBreakdownView`].
#[must_use]
pub fn render_cell_breakdown(
    breakdown: &CellBreakdownView,
    options: &BreakdownOptions,
    cx: &App,
) -> Div {
    let theme = Theme::get(cx);
    div()
        .flex()
        .flex_col()
        .gap(theme.space.sm)
        .child(
            div()
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(theme.colors.accent)
                .child(breakdown.label.clone()),
        )
        .child(render_breakdown_parts(breakdown, options, cx))
}

/// Renders the parts of a [`CellBreakdownView`] without a title: its text lines, area picture,
/// and tables, 8 px apart.
#[must_use]
pub fn render_breakdown_parts(
    breakdown: &CellBreakdownView,
    options: &BreakdownOptions,
    cx: &App,
) -> Div {
    let theme = Theme::get(cx);
    div()
        .flex()
        .flex_col()
        .gap(px(8.))
        .font_family(theme.text.family.clone())
        .text_size(px(BREAKDOWN_TEXT_SIZE))
        .line_height(gpui::relative(theme.text.line_height))
        .text_color(theme.colors.text)
        .children(
            breakdown
                .parts
                .iter()
                .enumerate()
                .map(|(index, part)| render_part(index, part, options, theme)),
        )
}

fn render_part(
    index: usize,
    part: &CellBreakdownPart,
    options: &BreakdownOptions,
    theme: &Theme,
) -> Div {
    let id = SharedString::from(format!("breakdown-part-{index}"));
    let mut section = div().flex().flex_col();
    if let Some(breakdown) = &part.breakdown {
        section = section.child(render_breakdown_view(&id, breakdown, options, theme));
    }
    if let Some(table) = &part.mod_table
        && let Some(rendered) = render_table(&format!("{id}-mods"), table, options, theme)
    {
        section = section.child(rendered);
    }
    section
}

/// Renders the text lines, the area picture, and the tables of one breakdown.
#[must_use]
pub fn render_breakdown_view(
    id: &str,
    breakdown: &BreakdownView,
    options: &BreakdownOptions,
    theme: &Theme,
) -> Div {
    let mut block = div().flex().flex_col();
    if !breakdown.lines.is_empty() {
        block = block.child(div().flex().flex_col().mb(px(7.)).children(
            breakdown.lines.iter().enumerate().map(|(line_idx, line)| {
                let line_id = SharedString::from(format!("{id}-line-{line_idx}"));
                let selector = line_id.to_string();
                div()
                    .debug_selector(move || selector.clone())
                    .child(render_keyword_spans(line_id, line, theme.colors.text))
            }),
        ));
    }
    if let Some(radius) = breakdown.radius {
        block = block.child(render_radius(radius, &options.art));
    }
    for (table_index, table) in breakdown.tables.iter().enumerate() {
        if let Some(rendered) = render_table(&format!("{id}-{table_index}"), table, options, theme)
        {
            block = block.child(rendered);
        }
    }
    block
}

/// Renders colored [`TextSpan`]s as a single [`StyledText`] line.
#[must_use]
pub fn render_text_spans(spans: &[TextSpan], default_color: Hsla, theme: &Theme) -> StyledText {
    let mut full = String::new();
    let mut runs = Vec::with_capacity(spans.len());
    for span in spans {
        if span.text.is_empty() {
            continue;
        }
        full.push_str(&span.text);
        let color = colors::tone_color(span.color.as_deref(), default_color);
        runs.push(TextRun {
            len: span.text.len(),
            font: gpui::font(theme.text.family.clone()),
            color,
            background_color: None,
            underline: None,
            strikethrough: None,
        });
    }
    StyledText::new(full).with_runs(runs)
}

/// Renders colored [`TextSpan`]s as a [`KeywordText`] line, keeping each span's color while
/// underlining keywords on Alt.
pub fn render_keyword_spans(
    id: impl Into<ElementId>,
    spans: &[TextSpan],
    default_color: Hsla,
) -> KeywordText {
    let mut full = String::new();
    let mut highlights = Vec::with_capacity(spans.len());
    for span in spans {
        if span.text.is_empty() {
            continue;
        }
        let start = full.len();
        full.push_str(&span.text);
        let color = colors::tone_color(span.color.as_deref(), default_color);
        highlights.push((
            start..full.len(),
            HighlightStyle {
                color: Some(color),
                ..HighlightStyle::default()
            },
        ));
    }
    KeywordText::new(id, full).with_highlights(highlights)
}

/// The text of `spans` without their colors.
#[must_use]
pub fn plain_text(spans: &[TextSpan]) -> String {
    spans.iter().map(|span| span.text.as_str()).collect()
}

/// Matches upstream `CalcBreakdownControl.lua` numeric right-alignment heuristic.
#[must_use]
pub fn is_numeric_cell_text(text: &str) -> bool {
    if text.is_empty() {
        return false;
    }
    let has_letters = text.chars().any(|ch| ch.is_ascii_alphabetic());
    let has_range = text.contains(" to ");
    let has_parens = text
        .find('(')
        .is_some_and(|open| text[open..].contains(')'));
    !has_letters || has_range || has_parens
}

fn kept_column_indexes(table: &BreakdownTableView) -> Vec<usize> {
    (0..table.columns.len())
        .filter(|&col_idx| {
            table
                .rows
                .iter()
                .any(|row| row.get(col_idx).is_some_and(|cell| !cell.spans.is_empty()))
        })
        .collect()
}

/// Renders a table, as `CalcBreakdownControl:DrawBreakdownTable`: columns that no row fills are
/// left out, columns are as wide as their text, and numbers in flagged columns align right.
fn render_table(
    id: &str,
    table: &BreakdownTableView,
    options: &BreakdownOptions,
    theme: &Theme,
) -> Option<Div> {
    let kept = kept_column_indexes(table);
    if kept.is_empty() {
        return None;
    }
    let mut group = div().flex().flex_col().mt(px(12.));
    if let Some(label) = &table.label {
        group = group.child(
            div()
                .mb(px(5.6))
                .text_size(px(12.))
                .text_color(theme.colors.text_muted)
                .child(format!("{label}:").to_uppercase()),
        );
    }
    let columns = kept.iter().filter_map(|&col_idx| {
        let column = table.columns.get(col_idx)?;
        Some(render_column(id, col_idx, column, table, options, theme))
    });
    group = group.child(
        div()
            .flex()
            .text_size(px(TABLE_TEXT_SIZE))
            .children(columns),
    );
    if let Some(footer) = &table.footer {
        group = group.child(
            div()
                .my(px(BREAKDOWN_TEXT_SIZE))
                .text_color(theme.colors.text_muted)
                .child(footer.clone()),
        );
    }
    Some(group)
}

fn table_cell(theme: &Theme) -> Div {
    div()
        .flex()
        .whitespace_nowrap()
        .px(px(TABLE_CELL_X))
        .py(px(TABLE_CELL_Y))
        .border_b_1()
        .border_color(colors::border())
        .line_height(gpui::relative(theme.text.line_height))
}

fn render_column(
    table_id: &str,
    col_idx: usize,
    column: &BreakdownColumnView,
    table: &BreakdownTableView,
    options: &BreakdownOptions,
    theme: &Theme,
) -> Div {
    let header = table_cell(theme)
        .font_weight(FontWeight::BOLD)
        .child(column.label.clone());
    let cells = table.rows.iter().enumerate().map(|(row_idx, row)| {
        let cell_id = SharedString::from(format!("{table_id}-{row_idx}-{col_idx}"));
        render_cell(cell_id, column, row.get(col_idx), options, theme)
    });
    div().flex().flex_col().child(header).children(cells)
}

fn render_cell(
    id: SharedString,
    column: &BreakdownColumnView,
    cell: Option<&BreakdownCellView>,
    options: &BreakdownOptions,
    theme: &Theme,
) -> gpui::AnyElement {
    let Some(cell) = cell else {
        return table_cell(theme).child("\u{a0}").into_any_element();
    };
    let align_right = column.right && is_numeric_cell_text(&plain_text(&cell.spans));
    let text = if cell.spans.is_empty() {
        StyledText::new("\u{a0}").into_any_element()
    } else {
        render_keyword_spans(
            SharedString::from(format!("{id}-text")),
            &cell.spans,
            theme.colors.text,
        )
        .into_any_element()
    };
    let content = table_cell(theme)
        .when(align_right, Styled::justify_end)
        .child(text);
    match (&cell.tooltip, &options.on_cell_tooltip) {
        (Some(tooltip), Some(listener)) => interactive_cell(
            id,
            content,
            tooltip.clone(),
            Rc::clone(listener),
            options.on_passive_node_click.clone(),
        ),
        _ => content.into_any_element(),
    }
}

/// An element over its parent that calls `on_bounds` with the window bounds of the parent after
/// each layout.
pub fn bounds_probe(on_bounds: impl Fn(Bounds<Pixels>, &mut App) + 'static) -> impl IntoElement {
    canvas(move |bounds, _, cx| on_bounds(bounds, cx), |_, (), _, _| {})
        .absolute()
        .top_0()
        .left_0()
        .size_full()
}

/// A cell that reports the pointer to `listener` and shows the green hover outline. Passive-node
/// cells also jump to their node on left click when `on_passive_node_click` is provided.
fn interactive_cell(
    id: SharedString,
    content: Div,
    tooltip: BreakdownCellTooltip,
    listener: CellTooltipListener,
    on_passive_node_click: Option<PassiveNodeClickListener>,
) -> gpui::AnyElement {
    let bounds = Rc::new(Cell::new(Bounds::default()));
    let probe = Rc::clone(&bounds);
    let (selector, group) = (id.to_string(), id.clone());
    let click_target = match (&tooltip, on_passive_node_click) {
        (BreakdownCellTooltip::PassiveNode { node_id }, Some(on_click)) => {
            Some((*node_id, on_click))
        }
        _ => None,
    };
    let mut cell = content
        .id(id)
        .debug_selector(|| selector)
        .group(group.clone())
        .relative()
        .child(bounds_probe(move |area, _| probe.set(area)))
        .child(
            div()
                .absolute()
                .inset_0()
                .border_1()
                .border_color(gpui::transparent_black())
                .group_hover(group, |style| style.border_color(rgb(0x40_ff_40))),
        )
        .hover_listener_mode(HoverListenerMode::InputModalityIndependent)
        .on_hover(move |hovered, window, cx| {
            let hover = hovered.then(|| CellTooltipHover {
                tooltip: tooltip.clone(),
                bounds: bounds.get(),
            });
            listener(hover, window, cx);
        });
    if let Some((node_id, on_click)) = click_target {
        cell = cell
            .cursor_pointer()
            .on_mouse_down(MouseButton::Left, move |_, window, cx| {
                cx.stop_propagation();
                on_click(node_id, window, cx);
            });
    }
    cell.into_any_element()
}

#[cfg(test)]
mod tests {
    use gpui::{Context, IntoElement, Render, TestAppContext, Window, div, prelude::*};
    use pob_build::{BreakdownView, CellBreakdownPart, CellBreakdownView, TextSpan};
    use rubigo::Theme;

    use super::{
        BREAKDOWN_TEXT_SIZE, BreakdownOptions, is_numeric_cell_text, render_breakdown_parts,
    };

    const LINES: usize = 4;
    /// Margin below the text lines of a breakdown.
    const LINES_MARGIN: f32 = 7.0;

    struct Lines(CellBreakdownView);

    impl Render for Lines {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            div().flex().flex_col().items_start().child(
                render_breakdown_parts(&self.0, &BreakdownOptions::default(), cx)
                    .debug_selector(|| "breakdown".to_owned()),
            )
        }
    }

    #[gpui::test]
    fn text_lines_use_the_theme_line_height(cx: &mut TestAppContext) {
        assert!(cx.update(rubigo::init).is_ok());
        let line = vec![TextSpan {
            text: "Total: 408".to_owned(),
            color: None,
        }];
        let breakdown = CellBreakdownView {
            label: "Life".to_owned(),
            parts: vec![CellBreakdownPart {
                label: None,
                breakdown: Some(BreakdownView {
                    lines: vec![line; LINES],
                    tables: Vec::new(),
                    radius: None,
                }),
                mods: Vec::new(),
                mod_table: None,
            }],
        };
        let (_, visual) = cx.add_window_view(|_, _| Lines(breakdown));
        visual.run_until_parked();
        let height = visual
            .debug_bounds("breakdown")
            .map(|b| f32::from(b.size.height));
        let line_height = visual.update(|_, cx| Theme::get(cx).text.line_height);
        #[expect(clippy::cast_precision_loss, reason = "a few lines")]
        let expected = LINES as f32 * BREAKDOWN_TEXT_SIZE * line_height + LINES_MARGIN;
        assert!(
            height.is_some_and(|height| (height - expected).abs() < 1.0),
            "{height:?} is not {expected}"
        );
    }

    #[test]
    fn numeric_alignment_matches_upstream_rules() {
        assert!(is_numeric_cell_text("120.5%"));
        assert!(is_numeric_cell_text("10 to 25"));
        assert!(is_numeric_cell_text("150 (Base)"));
        assert!(is_numeric_cell_text("+50"));
        assert!(!is_numeric_cell_text(""));
        assert!(!is_numeric_cell_text("Passive Tree"));
        assert!(!is_numeric_cell_text("Item) x (y"));
    }
}
