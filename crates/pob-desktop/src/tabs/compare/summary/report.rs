//! "Compare Power Report" of the Summary view: the metric, the categories, and the sortable table
//! of the changes of the compared build (`ComparePowerReportListControl`).

use gpui::{
    AnyElement, BoxShadow, Context, Div, FontWeight, IntoElement, SharedString, Window, div,
    prelude::*, px, white,
};
use pob_build::{ComparePowerCategories, ComparePowerCategory, ComparePowerRow};
use pob_session::BuildView;
use pob_session::views::DeltaDirection;
use pob_session::views::compare::power::{
    PowerColumn, category_label, impact_text, is_better, per_point_text, power_stat_format,
    shown_rows,
};
use rubigo::{Checkbox, FocusableRow, Theme};

use super::stats::{LINE_HEIGHT, TEXT_SIZE, cell, change_color, header_row};
use super::{CompareSummary, HoveredRow, ReportState};
use crate::tabs::compare::bars::{bar, field, field_checkbox, probe};
use crate::widgets::form::toggle_button::ToggleButton;
use crate::widgets::item_card::item_name_color;
use crate::widgets::{colors, form};

/// Widths of the Category, Name, impact, Points, and Per Point columns.
const COLUMNS: [f32; 5] = [110., 320., 190., 70., 110.];

const METRIC_TOOLTIP: &str = "Select a metric to calculate power report";

/// A check box of upstream: its field, label, and tooltip.
struct CategoryBox {
    id: &'static str,
    label: &'static str,
    tooltip: &'static str,
    get: fn(&ComparePowerCategories) -> bool,
    set: fn(&mut ComparePowerCategories, bool),
}

const CATEGORIES: [CategoryBox; 5] = [
    CategoryBox {
        id: "compare-power-tree",
        label: "Tree:",
        tooltip: "Include passive tree nodes from compared build",
        get: |c| c.tree,
        set: |c, on| c.tree = on,
    },
    CategoryBox {
        id: "compare-power-items",
        label: "Items:",
        tooltip: "Include items from compared build",
        get: |c| c.items,
        set: |c, on| c.items = on,
    },
    CategoryBox {
        id: "compare-power-skill-gems",
        label: "Skill gems:",
        tooltip: "Include skill gem groups unique to compared build",
        get: |c| c.skill_gems,
        set: |c, on| c.skill_gems = on,
    },
    CategoryBox {
        id: "compare-power-support-gems",
        label: "Support gems:",
        tooltip: "Include support gems from compared build's active skill",
        get: |c| c.support_gems,
        set: |c, on| c.support_gems = on,
    },
    CategoryBox {
        id: "compare-power-config",
        label: "Config:",
        tooltip: "Include config option differences from compared build",
        get: |c| c.config,
        set: |c, on| c.config = on,
    },
];

/// Whether a row shows a tooltip: a passive node or an item of the compared build.
pub(super) const fn has_tooltip(row: &ComparePowerRow) -> bool {
    matches!(
        (row.category, row.node_id, row.item_id),
        (ComparePowerCategory::Tree, Some(_), _) | (ComparePowerCategory::Item, _, Some(_))
    )
}

impl CompareSummary {
    /// The rows that the table shows, sorted by the column of the last header click.
    pub(super) fn shown_rows(&self, primary: &BuildView) -> Vec<ComparePowerRow> {
        match &self.report {
            ReportState::Ready(report) => shown_rows(
                &report.rows,
                power_stat_format(primary, &self.stat),
                self.column,
            ),
            ReportState::Idle | ReportState::Loading { .. } | ReportState::Error(_) => Vec::new(),
        }
    }

    fn render_controls(&self, cx: &Context<Self>) -> Div {
        bar(cx)
            .child(form::with_tooltip(
                "compare-power-metric-field",
                METRIC_TOOLTIP,
                field(
                    "Metric:",
                    probe("compare-power-metric", self.metric.clone()),
                    cx,
                ),
            ))
            .children(CATEGORIES.iter().map(|category| {
                let set = category.set;
                form::with_tooltip(
                    category.id,
                    category.tooltip,
                    probe(
                        category.id,
                        field_checkbox(
                            Checkbox::new(
                                category.id,
                                category.label,
                                (category.get)(&self.categories),
                            )
                            .label_before()
                            .on_change(cx.listener(
                                move |summary, on: &bool, _, cx| {
                                    summary.set_category(set, *on, cx);
                                },
                            )),
                            cx,
                        ),
                    ),
                )
            }))
    }

    fn render_header(&self, cx: &Context<Self>) -> Div {
        let theme = Theme::get(cx);
        let stat_label = self.stat_label().to_owned();
        let columns: [(Option<PowerColumn>, SharedString); 5] = [
            (Some(PowerColumn::Category), "Category".into()),
            (None, "Name".into()),
            (Some(PowerColumn::Impact), stat_label.into()),
            (Some(PowerColumn::Points), "Points".into()),
            (Some(PowerColumn::PerPoint), "Per Point".into()),
        ];
        header_row().children(columns.into_iter().zip(COLUMNS).enumerate().map(
            |(index, ((column, label), width))| {
                let Some(column) = column else {
                    return cell(width, label, false).into_any_element();
                };
                let pressed = self.column == column;
                div()
                    .id(("compare-power-sort", index))
                    .debug_selector(move || format!("compare-power-sort-{index}"))
                    .toggle_button(pressed)
                    .aria_label(label.clone())
                    .focusable_row(theme)
                    .cursor_pointer()
                    .when(pressed, |header| {
                        header.text_color(white()).shadow(vec![
                            BoxShadow::new(px(0.), px(-2.), theme.colors.accent_line).inset(),
                        ])
                    })
                    .on_click(cx.listener(move |summary, _, _, cx| summary.sort_by(column, cx)))
                    .child(cell(width, label, false))
                    .into_any_element()
            },
        ))
    }

    /// The text in place of an empty table. A failed report shows its error banner instead.
    pub(crate) fn status_text(&self) -> Option<String> {
        Some(match &self.report {
            ReportState::Idle => "Select a metric above to generate the power report.".to_owned(),
            ReportState::Loading { progress, .. } => {
                format!("Calculating... {}%", progress.percent())
            }
            ReportState::Ready(_) => "No differences found.".to_owned(),
            ReportState::Error(_) => return None,
        })
    }

    fn render_status(&self, cx: &Context<Self>) -> Option<AnyElement> {
        let text = self.status_text()?;
        let muted = !matches!(self.report, ReportState::Loading { .. });
        let theme = Theme::get(cx);
        Some(
            div()
                .debug_selector(|| "compare-power-status".to_owned())
                .px(px(9.6))
                .py(px(1.6))
                .when(muted, |status| status.text_color(theme.colors.text_muted))
                .child(text)
                .into_any_element(),
        )
    }

    fn render_rows(&self, primary: &BuildView, cx: &Context<Self>) -> Vec<AnyElement> {
        let theme = Theme::get(cx);
        let format = power_stat_format(primary, &self.stat);
        let [category, name, impact, points, per_point] = COLUMNS;
        self.shown_rows(primary)
            .iter()
            .enumerate()
            .map(|(index, row)| {
                let better = if is_better(row, format) {
                    DeltaDirection::Positive
                } else {
                    DeltaDirection::Negative
                };
                let name_color = row.rarity.as_deref().map_or(theme.colors.text, |rarity| {
                    item_name_color(&format!("Rarity: {rarity}"))
                });
                let interactive = has_tooltip(row);
                div()
                    .id(("compare-power-row", index))
                    .debug_selector(move || format!("compare-power-row-{index}"))
                    .flex()
                    .border_b_1()
                    .border_color(colors::border())
                    .when(interactive, |line| {
                        line.on_mouse_move(cx.listener(
                            move |summary, event: &gpui::MouseMoveEvent, _, cx| {
                                summary.hover_row(index, event.position, cx);
                            },
                        ))
                        .on_hover(cx.listener(
                            move |summary, hovered: &bool, _, cx| {
                                if !hovered {
                                    summary.end_hover(index, cx);
                                }
                            },
                        ))
                    })
                    .child(cell(category, category_label(row.category), false))
                    .child({
                        let name = cell(name, row.name.clone(), false)
                            .text_color(name_color)
                            .debug_selector(move || format!("compare-power-name-{index}"));
                        if interactive {
                            self.focus.track(&index, name, cx).0
                        } else {
                            name
                        }
                    })
                    .child(
                        cell(impact, impact_text(row, format), false)
                            .text_color(change_color(better, theme)),
                    )
                    .child(cell(
                        points,
                        row.points.map_or_default(|p| p.to_string()),
                        false,
                    ))
                    .child(cell(per_point, per_point_text(row, format), false))
                    .into_any_element()
            })
            .collect()
    }

    fn hover_row(
        &mut self,
        row: usize,
        position: gpui::Point<gpui::Pixels>,
        cx: &mut Context<Self>,
    ) {
        self.hovered = Some(HoveredRow { row, position });
        cx.notify();
    }

    /// Keeps a focus target for the name of each row with a tooltip. The tooltip of a focused name
    /// shows at its bottom right corner.
    pub(super) fn sync_focus(
        &mut self,
        primary: &BuildView,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let rows = self.shown_rows(primary);
        let keys = rows
            .iter()
            .enumerate()
            .filter(|(_, row)| has_tooltip(row))
            .map(|(index, _)| index);
        self.focus
            .sync(keys, window, cx, |summary, row, focused, name, cx| {
                if focused {
                    summary.hover_row(*row, name.get().bottom_right(), cx);
                } else {
                    summary.end_hover(*row, cx);
                }
            });
    }

    /// The focus handle of the name of the row `row`.
    #[cfg(test)]
    pub(crate) fn name_focus(&self, row: usize) -> Option<gpui::FocusHandle> {
        self.focus.handle(|index| *index == row)
    }

    fn end_hover(&mut self, row: usize, cx: &mut Context<Self>) {
        if self
            .hovered
            .as_ref()
            .is_some_and(|hovered| hovered.row == row)
        {
            self.hovered = None;
            cx.notify();
        }
    }

    /// The "Compare Power Report" section.
    pub(super) fn render_report(
        &self,
        primary: &BuildView,
        cx: &Context<Self>,
    ) -> impl IntoElement {
        let rows = self.render_rows(primary, cx);
        let error = match &self.report {
            ReportState::Error(message) => Some(message.clone()),
            ReportState::Idle | ReportState::Loading { .. } | ReportState::Ready(_) => None,
        };
        div()
            .flex()
            .flex_col()
            .flex_none()
            .child(
                div()
                    .mt(px(12.8))
                    .mb(px(6.4))
                    .text_size(px(16.38))
                    .font_weight(FontWeight::BOLD)
                    .child("Compare Power Report"),
            )
            .child(self.render_controls(cx))
            .when_some(error, |section, error| {
                section.child(form::error_banner(error))
            })
            .child(
                div()
                    .flex()
                    .flex_col()
                    .text_size(px(TEXT_SIZE))
                    .line_height(px(LINE_HEIGHT))
                    .debug_selector(|| "compare-power".to_owned())
                    .child(self.render_header(cx))
                    .when(rows.is_empty(), |table| {
                        table.children(self.render_status(cx))
                    })
                    .children(rows),
            )
    }
}
