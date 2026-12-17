//! Renders [`pob_app::CellBreakdownView`] text lines and modifier tables.

use gpui::{App, Div, FontWeight, Hsla, StyledText, TextRun, div, prelude::*, px};
use pob_app::{
    BreakdownCellView, BreakdownColumnView, BreakdownTableView, BreakdownView, CellBreakdownPart,
    CellBreakdownView, TextSpan,
};
use rubigo::Theme;

use super::colors;

/// Renders the parts of a [`CellBreakdownView`] (title, text lines, radius, and modifier tables).
#[must_use]
pub fn render_cell_breakdown(breakdown: &CellBreakdownView, cx: &App) -> Div {
    let theme = Theme::get(cx);
    let mut container = div()
        .flex()
        .flex_col()
        .gap(theme.space.sm)
        .font_family(theme.text.family.clone())
        .text_size(theme.text.small)
        .text_color(theme.colors.text)
        .child(
            div()
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(theme.colors.text)
                .child(breakdown.label.clone()),
        );

    for part in &breakdown.parts {
        container = container.child(render_part(part, theme));
    }
    container
}

fn render_part(part: &CellBreakdownPart, theme: &Theme) -> Div {
    let mut section = div().flex().flex_col().gap(theme.space.xs);
    if let Some(breakdown) = &part.breakdown {
        section = section.child(render_breakdown_view(breakdown, theme));
    }
    if let Some(table) = &part.mod_table
        && let Some(rendered) = render_table(table, theme)
    {
        section = section.child(rendered);
    }
    section
}

fn render_breakdown_view(breakdown: &BreakdownView, theme: &Theme) -> Div {
    let mut block = div().flex().flex_col().gap(theme.space.xs);
    if !breakdown.lines.is_empty() {
        let mut lines_div = div().flex().flex_col().gap(px(1.));
        for line in &breakdown.lines {
            lines_div = lines_div.child(render_text_spans(line, theme.colors.text, theme));
        }
        block = block.child(lines_div);
    }
    if let Some(radius) = breakdown.radius {
        let metres = radius / 10.0;
        block = block.child(
            div()
                .text_color(theme.colors.text_muted)
                .child(format!("Radius: {metres:.1} m")),
        );
    }
    for table in &breakdown.tables {
        if let Some(rendered) = render_table(table, theme) {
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

fn plain_text(spans: &[TextSpan]) -> String {
    let mut out = String::new();
    for span in spans {
        out.push_str(&span.text);
    }
    out
}

/// Matches upstream `CalcBreakdownControl.lua` numeric right-alignment heuristic.
#[must_use]
pub fn is_numeric_cell_text(text: &str) -> bool {
    if text.is_empty() {
        return false;
    }
    let has_letters = text.chars().any(|ch| ch.is_ascii_alphabetic());
    let has_range = text.contains(" to ");
    let has_parens = text.contains('(') && text.contains(')');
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

fn render_table(table: &BreakdownTableView, theme: &Theme) -> Option<Div> {
    let kept = kept_column_indexes(table);
    if kept.is_empty() {
        return None;
    }
    let columns: Vec<&BreakdownColumnView> = kept
        .iter()
        .filter_map(|&idx| table.columns.get(idx))
        .collect();
    if columns.is_empty() {
        return None;
    }

    let mut group = div().flex().flex_col().gap(px(2.));
    if let Some(label) = &table.label {
        group = group.child(
            div()
                .font_weight(FontWeight::MEDIUM)
                .text_color(theme.colors.text_muted)
                .child(format!("{label}:")),
        );
    }

    let mut col_row = div()
        .flex()
        .gap(theme.space.md)
        .border_t_1()
        .border_b_1()
        .border_color(theme.colors.hairline)
        .py(px(2.));

    for (display_idx, &col_idx) in kept.iter().enumerate() {
        let Some(col) = columns.get(display_idx) else {
            continue;
        };
        let mut column = div().flex().flex_col().gap(px(2.)).child(
            div()
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(theme.colors.text_muted)
                .whitespace_nowrap()
                .child(col.label.clone()),
        );
        for row in &table.rows {
            column = column.child(render_cell(col, row.get(col_idx), theme));
        }
        col_row = col_row.child(column);
    }
    group = group.child(col_row);

    if let Some(footer) = &table.footer {
        group = group.child(
            div()
                .text_color(theme.colors.text_muted)
                .child(footer.clone()),
        );
    }
    Some(group)
}

fn render_cell(col: &BreakdownColumnView, cell: Option<&BreakdownCellView>, theme: &Theme) -> Div {
    let Some(cell) = cell else {
        return div().min_h(px(15.));
    };
    let align_right = col.right && is_numeric_cell_text(&plain_text(&cell.spans));
    div()
        .flex()
        .min_h(px(15.))
        .whitespace_nowrap()
        .when(align_right, |el| {
            el.justify_end().font_family(theme.text.mono_family.clone())
        })
        .child(render_text_spans(&cell.spans, theme.colors.text, theme))
}

#[cfg(test)]
mod tests {
    use super::is_numeric_cell_text;

    #[test]
    fn numeric_alignment_matches_upstream_rules() {
        assert!(is_numeric_cell_text("120.5%"));
        assert!(is_numeric_cell_text("10 to 25"));
        assert!(is_numeric_cell_text("150 (Base)"));
        assert!(!is_numeric_cell_text(""));
        assert!(!is_numeric_cell_text("Passive Tree"));
    }
}
