//! Power Report drawer displayed under the tree toolbar when `Show Power Report` is active.

mod focus;
pub(crate) mod rows;

use gpui::{
    AnyElement, Context, Entity, FontWeight, Hsla, IntoElement, ParentElement, ScrollHandle,
    SharedString, Styled, Subscription, div, prelude::*, px, rgb,
};
use pob_build::{NodePowerResult, PowerMetric};
use pob_core::Game;
use pob_session::views::tree::nodes::TreeNodeView;
use rubigo::{
    Checkbox, FocusableRow, Scrollbar, Select, SelectEntry, SelectEvent, SelectPlacement, Theme,
};
use rustc_hash::FxHashMap;

use self::rows::{
    PowerReportFilter, PowerReportRow, PowerSortColumn, PowerTone, power_report_rows,
};
use crate::tabs::tree::toolbar::power_stats::metric_label;
use crate::widgets::colors;
use crate::widgets::focus_within::FocusTargets;
use rubigo::TextTooltip;

/// Tracks the focused row along with its allocated state when focused so allocation edits clear
/// focus even after undo.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct FocusedNode {
    node_id: u32,
    allocated: bool,
}

const COL_TYPE: f32 = 74.0;
const COL_NAME: f32 = 344.0;
const COL_POWER: f32 = 96.0;
const COL_POINTS: f32 = 60.0;
const COL_PER_POINT: f32 = 84.0;

/// Interactive state of the Power Report drawer.
pub(crate) struct PowerReportState {
    filter: PowerReportFilter,
    show_masteries: bool,
    sort: Option<PowerSortColumn>,
    focused: Option<FocusedNode>,
    hovered: Option<u32>,
    scope: (u64, PowerMetric, bool),
    filter_select: Entity<Select>,
    scroll_handle: ScrollHandle,
    /// The rows of nodes, by node ID.
    row_focus: FocusTargets<u32>,
    _subscription: Subscription,
}

impl PowerReportState {
    /// Creates the power report state and its filter selector.
    pub(crate) fn new<V: 'static>(access: fn(&mut V) -> &mut Self, cx: &mut Context<V>) -> Self {
        let entries = vec![
            SelectEntry::option("Show Unallocated"),
            SelectEntry::option("Show Unallocated & Clusters"),
            SelectEntry::option("Show Allocated"),
        ];
        let filter_select = cx.new(|cx| {
            Select::new("power-report-filter", entries, cx)
                .aria_label("Power report filter")
                .placement(SelectPlacement::Above)
                .compact()
                .selected(Some(0))
        });
        let subscription = cx.subscribe(&filter_select, move |view, _, event, cx| {
            if let SelectEvent::Change(index) = *event {
                let state = access(view);
                state.filter = PowerReportFilter::from_index(index);
                state.sort = Some(PowerSortColumn::Power);
                cx.notify();
            }
        });
        Self {
            filter: PowerReportFilter::Unallocated,
            show_masteries: true,
            sort: None,
            focused: None,
            hovered: None,
            scope: (0, PowerMetric::OffenseDefense, false),
            filter_select,
            scroll_handle: ScrollHandle::new(),
            row_focus: FocusTargets::default(),
            _subscription: subscription,
        }
    }

    /// Node ID currently focused by clicking a report row (for the canvas pink focus ring).
    #[must_use]
    pub(crate) fn focused_node(&self) -> Option<u32> {
        self.focused.map(|f| f.node_id)
    }

    /// Node ID currently hovered in the report table (for canvas path preview).
    #[must_use]
    pub(crate) const fn hovered_node(&self) -> Option<u32> {
        self.hovered
    }

    /// Sets the focused node when the user clicks a report row.
    pub(crate) fn set_focused(&mut self, node_id: u32, allocated: bool) {
        self.focused = Some(FocusedNode { node_id, allocated });
    }

    /// Sets the hovered report row node ID.
    pub(crate) fn set_hovered(&mut self, node_id: Option<u32>) {
        self.hovered = node_id;
    }

    /// Clears the canvas focus ring (for example on Escape).
    pub(crate) fn clear_focus(&mut self) -> bool {
        self.focused.take().is_some()
    }

    /// Clears hover preview when node power recalculates.
    pub(crate) fn clear_hover(&mut self) {
        self.hovered = None;
    }

    /// Resets focus/hover when build generation, metric, open state, or focused node allocation
    /// changes.
    pub(crate) fn sync(
        &mut self,
        generation: u64,
        metric: &PowerMetric,
        open: bool,
        is_allocated: impl Fn(u32) -> bool,
    ) {
        let next_scope = (generation, metric.clone(), open);
        if self.scope != next_scope {
            self.scope = next_scope;
            self.focused = None;
            self.hovered = None;
        }
        if let Some(focus) = self.focused
            && is_allocated(focus.node_id) != focus.allocated
        {
            self.focused = None;
        }
    }

    #[cfg(test)]
    pub(crate) fn set_filter(&mut self, filter: PowerReportFilter, cx: &mut gpui::App) {
        self.filter = filter;
        self.sort = Some(PowerSortColumn::Power);
        self.filter_select
            .update(cx, |s, cx| s.set_selected(Some(filter.index()), cx));
    }

    #[cfg(test)]
    pub(crate) fn set_show_masteries(&mut self, show: bool) {
        self.show_masteries = show;
        self.sort = Some(PowerSortColumn::Power);
    }

    /// Renders the 194 px drawer below `.tree-toolbar`.
    #[expect(
        clippy::too_many_arguments,
        reason = "Power report needs game, power state, node maps, and focus/hover callbacks."
    )]
    pub(crate) fn render<V: 'static>(
        &self,
        game: Game,
        metric: &PowerMetric,
        loading: bool,
        error: Option<&str>,
        result: Option<&NodePowerResult>,
        nodes: &FxHashMap<u32, TreeNodeView>,
        cluster_nodes: &FxHashMap<u32, TreeNodeView>,
        access: fn(&mut V) -> &mut Self,
        on_focus: impl Fn(&mut V, u32, bool, &mut Context<V>) + Clone + 'static,
        on_hover: impl Fn(&mut V, Option<u32>, &mut Context<V>) + Clone + 'static,
        cx: &Context<V>,
    ) -> AnyElement {
        let theme = Theme::get(cx);
        let label = metric_label(game, metric);
        let notice = header_notice(&label, loading, error, result);
        let is_error = error.is_some()
            && !loading
            && !matches!(
                result.map(|r| &r.request.metric),
                Some(PowerMetric::OffenseDefense)
            );
        let rows = result
            .filter(|r| !matches!(r.request.metric, PowerMetric::OffenseDefense))
            .map_or_default(|r| {
                power_report_rows(
                    r,
                    nodes,
                    cluster_nodes,
                    self.filter,
                    self.show_masteries,
                    self.sort,
                )
            });

        let header = self.render_header(notice, is_error, access, cx);
        let table_header = self.render_sort_header(&label, access, cx);
        let focused_id = self.focused_node();
        let row_elements: Vec<AnyElement> = rows
            .iter()
            .enumerate()
            .map(|(ix, row)| {
                render_row(
                    ix,
                    row,
                    !row.cluster && focused_id == Some(row.node_id),
                    &self.row_focus,
                    on_focus.clone(),
                    on_hover.clone(),
                    cx,
                )
            })
            .collect();

        div()
            .id("power-report-panel")
            .flex()
            .flex_col()
            .gap(px(3.))
            .w_full()
            .max_w(px(700.))
            .h(px(194.))
            .px(px(8.))
            .pt(px(3.))
            .pb(px(5.))
            .bg(theme.colors.surface)
            .border_t_1()
            .border_color(theme.colors.hairline)
            .text_size(theme.text.compact)
            .text_color(theme.colors.text)
            .child(header)
            .child(self.render_table_shell(table_header, row_elements))
            .into_any_element()
    }

    fn render_header<V: 'static>(
        &self,
        notice: String,
        is_error: bool,
        access: fn(&mut V) -> &mut Self,
        cx: &Context<V>,
    ) -> impl IntoElement {
        let theme = Theme::get(cx);
        let show_masteries = self.show_masteries;
        let masteries_entity = cx.entity().downgrade();
        div()
            .flex()
            .items_center()
            .gap(px(8.))
            .child(
                div()
                    .text_color(if is_error {
                        colors::danger()
                    } else {
                        theme.colors.text
                    })
                    .child(notice),
            )
            .child(
                div()
                    .ml_auto()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .child(
                        Checkbox::new("power-report-masteries", "Show Masteries:", show_masteries)
                            .label_before()
                            .text_size(theme.text.compact)
                            .on_change(move |checked, _, cx| {
                                let checked = *checked;
                                let _ = masteries_entity.update(cx, |view, cx| {
                                    let state = access(view);
                                    state.show_masteries = checked;
                                    state.sort = Some(PowerSortColumn::Power);
                                    cx.notify();
                                });
                            }),
                    )
                    .child(div().w(px(185.)).child(self.filter_select.clone())),
            )
    }

    fn render_table_shell(
        &self,
        table_header: impl IntoElement,
        row_elements: Vec<AnyElement>,
    ) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .border_1()
            .border_color(colors::border())
            .child(table_header)
            .child(
                div()
                    .flex()
                    .flex_1()
                    .min_h_0()
                    .w_full()
                    .min_w_0()
                    .overflow_hidden()
                    .child(
                        div()
                            .id("power-report-rows")
                            .flex()
                            .flex_col()
                            .flex_1()
                            .w_full()
                            .min_w_0()
                            .min_h_0()
                            .overflow_y_scroll()
                            .track_scroll(&self.scroll_handle)
                            .children(row_elements),
                    )
                    .child(
                        Scrollbar::vertical("power-report-scroll", &self.scroll_handle).auto_hide(),
                    ),
            )
    }

    fn render_sort_header<V: 'static>(
        &self,
        stat_label: &str,
        access: fn(&mut V) -> &mut Self,
        cx: &Context<V>,
    ) -> impl IntoElement {
        let theme = Theme::get(cx);
        let active = self.sort;
        let sort_col =
            |id: &'static str, text: String, col: PowerSortColumn, w: f32, right: bool| {
                let entity = cx.entity().downgrade();
                let is_active = active == Some(col);
                div()
                    .id(id)
                    .w(px(w))
                    .flex_shrink_0()
                    .px(px(6.))
                    .py(px(2.))
                    .flex()
                    .when(right, Styled::justify_end)
                    .font_weight(if is_active {
                        FontWeight::BOLD
                    } else {
                        FontWeight::SEMIBOLD
                    })
                    .text_color(if is_active {
                        theme.colors.accent
                    } else {
                        theme.colors.text_muted
                    })
                    .focusable_row(theme)
                    .cursor_pointer()
                    .hover(|style| style.text_color(theme.colors.text))
                    .on_click(move |_, _, cx| {
                        let _ = entity.update(cx, |view, cx| {
                            access(view).sort = Some(col);
                            cx.notify();
                        });
                    })
                    .child(text)
            };

        div()
            .flex()
            .items_center()
            .w_full()
            .border_b_1()
            .border_color(colors::border())
            .bg(theme.colors.background)
            .child(sort_col(
                "power-sort-type",
                "Type".to_owned(),
                PowerSortColumn::Type,
                COL_TYPE,
                false,
            ))
            .child(
                div()
                    .w(px(COL_NAME))
                    .flex_shrink_0()
                    .px(px(6.))
                    .py(px(2.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(theme.colors.text_muted)
                    .child("Node Name"),
            )
            .child(sort_col(
                "power-sort-power",
                stat_label.to_owned(),
                PowerSortColumn::Power,
                COL_POWER,
                true,
            ))
            .child(sort_col(
                "power-sort-points",
                "Points".to_owned(),
                PowerSortColumn::Points,
                COL_POINTS,
                true,
            ))
            .child(sort_col(
                "power-sort-per-point",
                "Per Point".to_owned(),
                PowerSortColumn::PerPoint,
                COL_PER_POINT,
                true,
            ))
    }
}

fn header_notice(
    label: &str,
    loading: bool,
    error: Option<&str>,
    result: Option<&NodePowerResult>,
) -> String {
    if result.is_some_and(|r| matches!(r.request.metric, PowerMetric::OffenseDefense)) {
        return format!("\"{label}\" not supported.  Select a specific stat from the dropdown.");
    }
    if loading {
        return "Building Power Report...".to_owned();
    }
    if let Some(err) = error {
        return format!("Power report failed: {err}");
    }
    if result.is_none() {
        return "Building Tree...".to_owned();
    }
    "Click to focus node on tree".to_owned()
}

fn tone_color(tone: PowerTone, theme: &Theme) -> Hsla {
    match tone {
        PowerTone::Positive => colors::ok(),
        PowerTone::Negative => colors::danger(),
        PowerTone::Neutral => theme.colors.text_muted,
    }
}

fn render_row<V: 'static>(
    ix: usize,
    row: &PowerReportRow,
    is_focused: bool,
    row_focus: &FocusTargets<u32>,
    on_focus: impl Fn(&mut V, u32, bool, &mut Context<V>) + 'static,
    on_hover: impl Fn(&mut V, Option<u32>, &mut Context<V>) + 'static,
    cx: &Context<V>,
) -> AnyElement {
    let theme = Theme::get(cx);
    let node_id = row.node_id;
    let allocated = row.allocated;
    let is_cluster = row.cluster;
    let tip_text: SharedString = row.stats.join("\n").into();
    let click_entity = cx.entity().downgrade();
    let hover_entity = cx.entity().downgrade();

    let mut line = div()
        .id(("power-report-row", ix))
        .flex()
        .items_center()
        .w_full()
        .border_b_1()
        .border_color(colors::border())
        .when(is_focused, |el| {
            el.bg(rgb(0x0014_1416))
                .border_l_2()
                .border_color(rgb(0xff_4f_d8))
        })
        .hover(|style| style.bg(rgb(0x0014_1416)))
        .child(
            div()
                .w(px(COL_TYPE))
                .flex_shrink_0()
                .px(px(6.))
                .py(px(2.))
                .text_color(theme.colors.text_muted)
                .child(row.node_type),
        )
        .child(
            div()
                .id(("power-report-node", ix))
                .w(px(COL_NAME))
                .flex_shrink_0()
                .px(px(6.))
                .py(px(2.))
                .overflow_hidden()
                .whitespace_nowrap()
                .text_ellipsis()
                .when(!tip_text.is_empty(), |el| {
                    el.tooltip(move |_, cx| {
                        let text = tip_text.clone();
                        cx.new(|_| TextTooltip(text)).into()
                    })
                })
                .child(row.name.clone()),
        )
        .child(metric_cell(
            COL_POWER,
            &row.power_text,
            tone_color(row.power_tone, theme),
        ))
        .child(metric_cell(COL_POINTS, &row.points_text, theme.colors.text))
        .child(metric_cell(
            COL_PER_POINT,
            &row.per_point_text,
            tone_color(row.per_point_tone, theme),
        ));

    if !is_cluster {
        line = row_focus
            .track(&node_id, line, cx)
            .0
            .cursor_pointer()
            .on_hover(move |hovered, _, cx| {
                let target = (*hovered).then_some(node_id);
                let _ = hover_entity.update(cx, |view, cx| on_hover(view, target, cx));
            })
            .on_click(move |_, _, cx| {
                let _ = click_entity.update(cx, |view, cx| on_focus(view, node_id, allocated, cx));
            });
    }
    line.into_any_element()
}

fn metric_cell(width: f32, text: &str, color: Hsla) -> impl IntoElement {
    div()
        .w(px(width))
        .flex_shrink_0()
        .px(px(6.))
        .py(px(2.))
        .flex()
        .justify_end()
        .text_color(color)
        .child(text.to_owned())
}
