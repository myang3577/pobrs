//! The table of the Power view: the metric, the categories, and the sortable changes from the parts
//! of the compared build (`ComparePowerReportListControl`).

use gpui::{
    AnyElement, Context, Div, FontWeight, IntoElement, SharedString, Window, div, prelude::*, px,
    relative,
};
use pob_build::{ComparePowerCategories, ComparePowerCategory, ComparePowerRow};
use pob_session::BuildView;
use pob_session::views::DeltaDirection;
use pob_session::views::compare::power::{
    PowerColumn, PowerStatFormat, category_label, impact_text, is_better, per_point_text,
    power_stat_format, shown_rows,
};
use rubigo::{Checkbox, FocusableRow, Icon, IconName, Panel, Theme};

use super::{ComparePower, HoveredRow, ReportState};
use crate::assets::item_art::{
    base_art_path, item_art_asset, item_art_manifest, render_item_art_thumb,
};
use crate::tabs::compare::bars::{field, probe};
use crate::tabs::compare::summary::change_color;
use crate::widgets::form;
use crate::widgets::form::toggle_button::ToggleButton;
use crate::widgets::item_card::item_name_color;

/// The parts of the width of the category, impact, points, and per point columns. The name has the
/// rest.
const CATEGORY_PART: f32 = 0.13;
const IMPACT_PART: f32 = 0.24;
const POINTS_PART: f32 = 0.115;
const PER_POINT_PART: f32 = 0.14;
/// Size of the art of a row.
const ART_PX: f32 = 22.;
/// Greatest width of the list of metrics.
const METRIC_WIDTH: f32 = 300.;

const METRIC_TOOLTIP: &str = "Choose the stat to calculate.";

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
        label: "Tree",
        tooltip: "Include the passives of the compared build.",
        get: |c| c.tree,
        set: |c, on| c.tree = on,
    },
    CategoryBox {
        id: "compare-power-items",
        label: "Gear",
        tooltip: "Include the items of the compared build.",
        get: |c| c.items,
        set: |c, on| c.items = on,
    },
    CategoryBox {
        id: "compare-power-skill-gems",
        label: "Skill gems",
        tooltip: "Include the skill gem groups that only the compared build has.",
        get: |c| c.skill_gems,
        set: |c, on| c.skill_gems = on,
    },
    CategoryBox {
        id: "compare-power-support-gems",
        label: "Support gems",
        tooltip: "Include the support gems of the main skill of the compared build.",
        get: |c| c.support_gems,
        set: |c, on| c.support_gems = on,
    },
    CategoryBox {
        id: "compare-power-config",
        label: "Config",
        tooltip: "Include the config options that differ.",
        get: |c| c.config,
        set: |c, on| c.config = on,
    },
];

/// A cell of a table that has `part` of its width.
fn cell(part: f32) -> Div {
    div()
        .w(relative(part))
        .flex_none()
        .px(px(8.))
        .py(px(4.))
        .truncate()
}

/// A cell of a number, at the right side of its column.
fn number_cell(part: f32) -> Div {
    cell(part).text_right()
}

fn name_cell() -> Div {
    div().flex_1().min_w_0().px(px(8.)).py(px(4.))
}

const fn category_icon(category: ComparePowerCategory) -> IconName {
    match category {
        ComparePowerCategory::Tree => IconName::Waypoints,
        ComparePowerCategory::Item => IconName::Shirt,
        ComparePowerCategory::SkillGem | ComparePowerCategory::SupportGem => IconName::Gem,
        ComparePowerCategory::Config => IconName::SlidersHorizontal,
    }
}

/// The base item of the gem `name` of `build`.
fn gem_base<'a>(build: &'a BuildView, name: &str) -> Option<&'a str> {
    build
        .skills
        .iter()
        .flat_map(|group| &group.gems)
        .find(|gem| gem.name_spec == name)?
        .base_id
        .as_deref()
}

/// Whether a row shows a tooltip: a passive node or an item of the compared build.
pub(super) const fn has_tooltip(row: &ComparePowerRow) -> bool {
    matches!(
        (row.category, row.node_id, row.item_id),
        (ComparePowerCategory::Tree, Some(_), _) | (ComparePowerCategory::Item, _, Some(_))
    )
}

impl ComparePower {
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
        let metric = field(
            "Stat",
            probe("compare-power-metric", self.metric.clone()),
            cx,
        );
        let categories = div()
            .flex()
            .flex_wrap()
            .gap_x(px(16.))
            .gap_y(px(8.))
            .children(CATEGORIES.iter().map(|category| {
                let set = category.set;
                let checked = (category.get)(&self.categories);
                form::with_tooltip(
                    category.id,
                    category.tooltip,
                    probe(
                        category.id,
                        Checkbox::new(category.id, category.label, checked).on_change(cx.listener(
                            move |power, on: &bool, _, cx| {
                                power.set_category(set, *on, cx);
                            },
                        )),
                    ),
                )
            }));
        div()
            .flex()
            .flex_col()
            .gap(px(12.))
            .child(
                form::with_tooltip("compare-power-metric-field", METRIC_TOOLTIP, metric)
                    .w(px(METRIC_WIDTH)),
            )
            .child(categories)
    }

    fn render_header(&self, cx: &Context<Self>) -> Div {
        let theme = Theme::get(cx);
        let stat_label = match self.stat_label() {
            "" => "Change",
            label => label,
        };
        let columns: [(Option<PowerColumn>, SharedString, Div); 5] = [
            (
                Some(PowerColumn::Category),
                "Kind".into(),
                cell(CATEGORY_PART),
            ),
            (None, "Name".into(), name_cell()),
            (
                Some(PowerColumn::Impact),
                stat_label.to_owned().into(),
                number_cell(IMPACT_PART),
            ),
            (
                Some(PowerColumn::Points),
                "Points".into(),
                number_cell(POINTS_PART),
            ),
            (
                Some(PowerColumn::PerPoint),
                "Per point".into(),
                number_cell(PER_POINT_PART),
            ),
        ];
        div()
            .flex()
            .text_size(theme.text.compact)
            .text_color(theme.colors.text_muted)
            .children(
                columns
                    .into_iter()
                    .enumerate()
                    .map(|(index, (column, label, cell))| {
                        let Some(column) = column else {
                            return cell.child(label).into_any_element();
                        };
                        let pressed = self.column == column;
                        cell.id(("compare-power-sort", index))
                            .debug_selector(move || format!("compare-power-sort-{index}"))
                            .toggle_button(pressed)
                            .aria_label(label.clone())
                            .focusable_row(theme)
                            .cursor_pointer()
                            .hover(|style| style.text_color(theme.colors.text))
                            .when(pressed, |header| {
                                header
                                    .text_color(theme.colors.text)
                                    .border_b_2()
                                    .border_color(theme.colors.accent)
                            })
                            .on_click(cx.listener(move |power, _, _, cx| power.sort_by(column, cx)))
                            .child(label)
                            .into_any_element()
                    }),
            )
    }

    /// The text in place of an empty table. A failed report shows its error banner instead.
    pub(crate) fn status_text(&self) -> Option<String> {
        Some(match &self.report {
            ReportState::Idle => {
                "Choose a stat to see what each part of the compared build changes.".to_owned()
            }
            ReportState::Loading { progress, .. } => {
                format!("Calculating… {}%", progress.percent())
            }
            ReportState::Ready(_) => "No part of the compared build changes this stat.".to_owned(),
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
                .px(px(8.))
                .py(px(8.))
                .when(muted, |status| status.text_color(theme.colors.text_muted))
                .child(text)
                .into_any_element(),
        )
    }

    /// The art of the item or the gem of `row`, else the icon of its kind.
    fn row_art(
        &self,
        row: &ComparePowerRow,
        compared: &BuildView,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let art = {
            let session = self.model.read(cx).session().read(cx).build_session();
            match row.category {
                ComparePowerCategory::Item => row
                    .item_id
                    .and_then(|id| compared.all_items.iter().find(|item| item.id == id))
                    .and_then(|item| item_art_asset(session, compared.game, item.into()))
                    .map(|art| art.path),
                ComparePowerCategory::SkillGem | ComparePowerCategory::SupportGem => {
                    gem_base(compared, &row.name)
                        .zip(item_art_manifest(session, compared.game))
                        .and_then(|(base, manifest)| base_art_path(&manifest, base))
                }
                ComparePowerCategory::Tree | ComparePowerCategory::Config => None,
            }
        };
        let thumb = art.and_then(|path| render_item_art_thumb(&path, ART_PX, window, cx));
        let muted = Theme::get(cx).colors.text_muted;
        div()
            .size(px(ART_PX))
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .child(thumb.unwrap_or_else(|| {
                Icon::new(category_icon(row.category))
                    .size(px(16.))
                    .color(muted)
                    .into_any_element()
            }))
            .into_any_element()
    }

    fn render_rows(
        &self,
        (primary, compared): (&BuildView, &BuildView),
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let format = power_stat_format(primary, &self.stat);
        self.shown_rows(primary)
            .iter()
            .enumerate()
            .map(|(index, row)| {
                let art = self.row_art(row, compared, window, cx);
                self.render_row(index, row, format, art, cx)
            })
            .collect()
    }

    fn render_row(
        &self,
        index: usize,
        row: &ComparePowerRow,
        format: PowerStatFormat,
        art: AnyElement,
        cx: &Context<Self>,
    ) -> AnyElement {
        let theme = Theme::get(cx);
        let better = if is_better(row, format) {
            DeltaDirection::Positive
        } else {
            DeltaDirection::Negative
        };
        let name_color = row.rarity.as_deref().map_or(theme.colors.text, |rarity| {
            item_name_color(&format!("Rarity: {rarity}"))
        });
        let interactive = has_tooltip(row);
        let name = name_cell()
            .flex()
            .items_center()
            .gap(px(8.))
            .debug_selector(move || format!("compare-power-name-{index}"))
            .child(art)
            .child(
                div()
                    .min_w_0()
                    .text_color(name_color)
                    .child(row.name.clone()),
            );
        let name = if interactive {
            self.focus.track(&index, name, cx).0
        } else {
            name
        };
        let points = row.points.map_or_default(|points| points.to_string());
        div()
            .id(("compare-power-row", index))
            .debug_selector(move || format!("compare-power-row-{index}"))
            .flex()
            .items_center()
            .border_t(theme.border.width)
            .border_color(theme.colors.hairline)
            .when(interactive, |line| {
                line.on_mouse_move(cx.listener(
                    move |power, event: &gpui::MouseMoveEvent, _, cx| {
                        power.hover_row(index, event.position, cx);
                    },
                ))
                .on_hover(cx.listener(move |power, hovered: &bool, _, cx| {
                    if !hovered {
                        power.end_hover(index, cx);
                    }
                }))
            })
            .child(
                cell(CATEGORY_PART)
                    .text_color(theme.colors.text_muted)
                    .child(category_label(row.category)),
            )
            .child(name)
            .child(
                number_cell(IMPACT_PART)
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(change_color(better, theme))
                    .child(impact_text(row, format)),
            )
            .child(number_cell(POINTS_PART).child(points))
            .child(number_cell(PER_POINT_PART).child(per_point_text(row, format)))
            .into_any_element()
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
            .sync(keys, window, cx, |power, row, focused, name, cx| {
                if focused {
                    power.hover_row(*row, name.get().bottom_right(), cx);
                } else {
                    power.end_hover(*row, cx);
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

    /// The panel of the report.
    pub(super) fn render_report(
        &self,
        builds: (&BuildView, &BuildView),
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let rows = self.render_rows(builds, window, cx);
        let error = match &self.report {
            ReportState::Error(message) => Some(message.clone()),
            ReportState::Idle | ReportState::Loading { .. } | ReportState::Ready(_) => None,
        };
        let accent = Theme::get(cx).colors.accent;
        let sentence = "How much your build changes when you take one part of the compared build.";
        probe(
            "compare-power",
            Panel::new("Power of each difference")
                .icon(IconName::BicepsFlexed, accent)
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(12.))
                        .child(form::muted(sentence, cx))
                        .child(self.render_controls(cx))
                        .children(error.map(form::error_banner))
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .child(self.render_header(cx))
                                .when(rows.is_empty(), |table| {
                                    table.children(self.render_status(cx))
                                })
                                .children(rows),
                        ),
                ),
        )
    }
}
