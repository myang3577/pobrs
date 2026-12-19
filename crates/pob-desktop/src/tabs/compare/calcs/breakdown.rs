//! The breakdown of the shown row for both builds (`CompareCalcsHelpers.DrawCalcsTooltip`): the
//! breakdown lines of each build, then the modifiers that both builds have and those of one
//! build only. It stays at the lower right, over the rows, so that it does not move them.

use gpui::{
    AnyElement, App, Div, FontWeight, IntoElement, Pixels, SharedString, Window, deferred, div,
    prelude::*, px,
};
use pob_build::{BreakdownEntry, CellBreakdownPart, CellBreakdownView};
use pob_workbench::views::compare::calcs::{common_value, entry_value, group_mods, mod_type_label};
use rubigo::{Theme, layers};

use super::CompareCalcs;
use super::fetch::CellBreakdowns;
use crate::widgets::breakdown::{BreakdownOptions, render_breakdown_view};
use crate::widgets::colors;

const PANEL_WIDTH: f32 = 576.0;
const PANEL_MARGIN: f32 = 16.0;
const GROUP_TEXT_SIZE: f32 = 12.0;
const TABLE_TEXT_SIZE: f32 = 13.6;

/// A modifier row: its value as the panel shows it, and its entry.
struct ModRow<'a> {
    value: String,
    entry: &'a BreakdownEntry,
}

/// An upper-case group heading (`.breakdown-group h4`).
fn group_heading(text: &str, theme: &Theme) -> Div {
    div()
        .mt(px(12.))
        .mb(px(5.6))
        .text_size(px(GROUP_TEXT_SIZE))
        .text_color(theme.colors.text_muted)
        .child(text.to_uppercase())
}

fn table_cell() -> Div {
    div()
        .flex()
        .whitespace_nowrap()
        .px(px(7.2))
        .py(px(3.2))
        .border_b_1()
        .border_color(colors::border())
}

fn badge(entry: &BreakdownEntry, theme: &Theme) -> Div {
    div()
        .px(px(5.6))
        .text_size(px(11.5))
        .font_weight(FontWeight::SEMIBOLD)
        .bg(colors::panel_raised())
        .border_1()
        .border_color(colors::border())
        .text_color(theme.colors.text)
        .child(mod_type_label(entry.mod_type))
}

/// A titled table of modifiers. `None` without modifiers.
fn mod_group(title: &str, rows: &[ModRow<'_>], theme: &Theme) -> Option<Div> {
    if rows.is_empty() {
        return None;
    }
    let column = |cells: Vec<AnyElement>| div().flex().flex_col().children(cells);
    let cells = |cell: &dyn Fn(&ModRow<'_>) -> AnyElement| rows.iter().map(cell).collect();
    Some(
        div()
            .flex()
            .flex_col()
            .child(group_heading(title, theme))
            .child(
                div()
                    .flex()
                    .text_size(px(TABLE_TEXT_SIZE))
                    .child(column(cells(&|row| {
                        table_cell().child(row.value.clone()).into_any_element()
                    })))
                    .child(column(cells(&|row| {
                        table_cell()
                            .child(badge(row.entry, theme))
                            .into_any_element()
                    })))
                    .child(column(cells(&|row| {
                        table_cell()
                            .child(row.entry.mod_name.clone())
                            .into_any_element()
                    })))
                    .child(column(cells(&|row| {
                        table_cell()
                            .text_color(theme.colors.text_muted)
                            .child(row.entry.source.clone())
                            .into_any_element()
                    }))),
            ),
    )
}

fn only_rows(entries: &[BreakdownEntry]) -> Vec<ModRow<'_>> {
    entries
        .iter()
        .map(|entry| ModRow {
            value: entry_value(entry.mod_type, entry.value),
            entry,
        })
        .collect()
}

/// The labels of the parts of both breakdowns, in the order of the active build.
fn part_labels(breakdowns: &CellBreakdowns) -> Vec<Option<String>> {
    let mut labels = Vec::new();
    let parts = [&breakdowns.primary, &breakdowns.compared]
        .into_iter()
        .flatten()
        .flat_map(|breakdown| &breakdown.parts);
    for part in parts {
        if !labels.contains(&part.label) {
            labels.push(part.label.clone());
        }
    }
    labels
}

fn part_of<'a>(
    breakdown: Option<&'a CellBreakdownView>,
    label: Option<&String>,
) -> Option<&'a CellBreakdownPart> {
    breakdown?
        .parts
        .iter()
        .find(|part| part.label.as_ref() == label)
}

/// The text of one build in a part, under the name of the build.
fn build_lines(
    name: &str,
    part: Option<&CellBreakdownPart>,
    id: &str,
    theme: &Theme,
) -> Option<Div> {
    let breakdown = part?.breakdown.as_ref()?;
    let options = BreakdownOptions::default();
    Some(
        div()
            .flex()
            .flex_col()
            .child(group_heading(&format!("{name}:"), theme))
            .child(render_breakdown_view(id, breakdown, &options, theme)),
    )
}

/// The labels of the builds, for the headings of the panel.
pub(super) struct BuildNames {
    pub(super) primary: String,
    pub(super) compared: String,
}

fn render_part(
    index: usize,
    label: Option<&String>,
    breakdowns: &CellBreakdowns,
    names: &BuildNames,
    theme: &Theme,
) -> Div {
    let own = part_of(breakdowns.primary.as_ref(), label);
    let other = part_of(breakdowns.compared.as_ref(), label);
    let empty = Vec::new();
    let groups = group_mods(
        own.map_or(&empty, |part| &part.mods),
        other.map_or(&empty, |part| &part.mods),
    );
    let common: Vec<_> = groups
        .common
        .iter()
        .map(|common| ModRow {
            value: common_value(common),
            entry: &common.primary,
        })
        .collect();
    div()
        .flex()
        .flex_col()
        .children(build_lines(
            &names.primary,
            own,
            &format!("compare-breakdown-{index}-primary"),
            theme,
        ))
        .children(build_lines(
            &names.compared,
            other,
            &format!("compare-breakdown-{index}-compared"),
            theme,
        ))
        .children(label.map(|label| {
            div()
                .my(px(18.6))
                .font_weight(FontWeight::BOLD)
                .child(format!("{label}:"))
        }))
        .children(mod_group("Common", &common, theme))
        .children(mod_group(
            &format!("{} only", names.primary),
            &only_rows(&groups.primary_only),
            theme,
        ))
        .children(mod_group(
            &format!("{} only", names.compared),
            &only_rows(&groups.compared_only),
            theme,
        ))
}

/// The panel of the row `label` with the breakdowns of both builds.
pub(super) fn render_panel(
    label: &str,
    breakdowns: &CellBreakdowns,
    names: &BuildNames,
    window: &Window,
    cx: &App,
) -> AnyElement {
    let theme = Theme::get(cx);
    let viewport = window.viewport_size();
    let width: Pixels = px(PANEL_WIDTH).min(viewport.width * 0.45);
    let panel = div()
        .id("compare-calcs-breakdown")
        .debug_selector(|| "compare-calcs-breakdown".to_owned())
        .absolute()
        .right(px(PANEL_MARGIN))
        .bottom(px(PANEL_MARGIN))
        .w(width)
        .max_h(viewport.height * 0.6)
        .overflow_hidden()
        .px(px(16.))
        .py(px(12.))
        .bg(theme.colors.background)
        .border_1()
        .border_color(theme.colors.border_strong)
        .text_color(theme.colors.text)
        .child(
            div()
                .mb(px(8.))
                .text_size(px(15.2))
                .font_weight(FontWeight::BOLD)
                .text_color(theme.colors.accent)
                .child(SharedString::from(label.to_owned())),
        )
        .children(
            part_labels(breakdowns)
                .iter()
                .enumerate()
                .map(|(index, part)| render_part(index, part.as_ref(), breakdowns, names, theme)),
        );
    deferred(panel)
        .with_priority(layers::TOOLTIP)
        .into_any_element()
}

impl CompareCalcs {
    /// The breakdown panel of the shown row, if it has a breakdown.
    pub(super) fn render_breakdown(&self, window: &Window, cx: &App) -> Option<AnyElement> {
        let row = self.shown_row().filter(|row| row.cell_id.is_some())?;
        let names = BuildNames {
            primary: self.primary.read(cx).label(cx),
            compared: self.compared.read(cx).label(cx),
        };
        Some(render_panel(
            &row.label,
            &self.breakdowns.shown(),
            &names,
            window,
            cx,
        ))
    }
}
