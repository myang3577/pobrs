//! The Summary view of the Compare tab (`CompareTab:DrawSummary`): the stats of both builds and the
//! Compare Power Report.

mod report;
mod stats;
mod tooltip;

use std::time::Duration;

use gpui::{
    App, AppContext, Context, Entity, IntoElement, Pixels, Point, Render, ScrollHandle,
    Subscription, Task, Window, div, prelude::*, px,
};
use pob_build::{CancelToken, ComparePowerCategories, ComparePowerReport, WorkProgress};
use pob_core::Game;
use pob_session::views::compare::power::PowerColumn;
use rubigo::{ScrollArea, ScrollAxes, Scrollbar, Select, SelectEntry, SelectEvent};

use self::tooltip::NodeViews;
use super::ComparedBuilds;
use super::bars::LIST_MAX_WIDTH;
use super::item_diffs::ItemDiffs;
use crate::session::CancelableTask;
use crate::tabs::tree::toolbar::power_stats::power_stat_options;
use crate::widgets::input::focus_within::FocusTargets;

/// The first entry of the metric list, which calculates nothing.
const NO_METRIC: &str = "-- Select Metric --";
/// How often the view shows the progress of a calculating report again.
const PROGRESS_INTERVAL: Duration = Duration::from_millis(100);

/// What the report shows.
enum ReportState {
    /// No metric is selected.
    Idle,
    /// The report calculates, with its progress, which `_redraw` shows again at intervals.
    Loading {
        progress: WorkProgress,
        _redraw: Task<()>,
    },
    /// The calculation failed.
    Error(String),
    /// The rows of the report.
    Ready(ComparePowerReport),
}

/// What a report calculates, so that a result of an older request does not show.
#[derive(Clone, PartialEq)]
struct ReportRequest {
    stat: String,
    categories: ComparePowerCategories,
    index: usize,
    primary_revision: u64,
    compared_revision: u64,
}

/// The report row under the pointer, and the pointer in the window. For a focused row, the
/// bottom right corner of its name.
struct HoveredRow {
    row: usize,
    position: Point<Pixels>,
}

/// The Summary view.
pub(crate) struct CompareSummary {
    model: Entity<ComparedBuilds>,
    pub(crate) metric: Entity<Select>,
    /// The game of the metric list, and the output name of each stat after `NO_METRIC`.
    metric_stats: Option<(Game, Vec<(String, String)>)>,
    stat: String,
    categories: ComparePowerCategories,
    pub(crate) column: PowerColumn,
    /// Whether the view shows. Only a shown view calculates the report.
    active: bool,
    report: ReportState,
    request: Option<ReportRequest>,
    task: Option<CancelableTask>,
    hovered: Option<HoveredRow>,
    /// The names of the rows with a tooltip, whose focus counts as a hover.
    focus: FocusTargets<usize>,
    node_views: NodeViews,
    /// The stat changes on the card of the hovered item row.
    item_diffs: ItemDiffs,
    scroll: ScrollHandle,
    _subscriptions: Vec<Subscription>,
}

impl CompareSummary {
    /// The view of the builds of `model`.
    pub(crate) fn new(
        model: Entity<ComparedBuilds>,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let metric = cx.new(|cx| {
            Select::new("compare-power-metric", Vec::new(), cx)
                .aria_label("Power report metric")
                .compact()
                .filterable(true)
                .fit_widest_option(px(LIST_MAX_WIDTH))
        });
        let session = model.read(cx).session().clone();
        let subscriptions = vec![
            cx.observe(&model, |summary, _, cx| summary.sync(cx)),
            cx.observe(&session, |summary, _, cx| summary.sync(cx)),
            cx.subscribe(&metric, |summary, _, event, cx| {
                if let SelectEvent::Change(index) = *event {
                    summary.choose_metric(index, cx);
                }
            }),
        ];
        let mut summary = Self {
            model,
            metric,
            metric_stats: None,
            stat: String::new(),
            categories: ComparePowerCategories {
                tree: true,
                items: true,
                skill_gems: true,
                support_gems: true,
                config: true,
            },
            column: PowerColumn::Impact,
            active: false,
            report: ReportState::Idle,
            request: None,
            task: None,
            hovered: None,
            focus: FocusTargets::default(),
            node_views: NodeViews::default(),
            item_diffs: ItemDiffs::default(),
            scroll: ScrollHandle::new(),
            _subscriptions: subscriptions,
        };
        summary.sync(cx);
        summary
    }

    /// Sets whether the view shows. Hiding the view stops the calculation of the report.
    pub(crate) fn set_active(&mut self, active: bool, cx: &mut Context<Self>) {
        if self.active == active {
            return;
        }
        self.active = active;
        if !active {
            self.hovered = None;
            if self.task.take().is_some() {
                // The report did not finish: calculate it again when the view shows.
                self.request = None;
            }
        }
        self.sync(cx);
    }

    /// The token that cancels the report while it calculates.
    #[cfg(test)]
    pub(crate) fn report_cancel(&self) -> Option<&CancelToken> {
        self.task.as_ref().map(CancelableTask::cancel_token)
    }

    /// The revision of the active build that the report belongs to.
    #[cfg(test)]
    pub(crate) fn report_revision(&self) -> Option<u64> {
        self.request
            .as_ref()
            .map(|request| request.primary_revision)
    }

    /// The output name of the selected stat. Empty without a metric.
    #[cfg(test)]
    pub(crate) fn stat(&self) -> &str {
        &self.stat
    }

    /// The scroll position of the view.
    #[cfg(test)]
    pub(crate) fn scroll(&self) -> &ScrollHandle {
        &self.scroll
    }

    /// The categories of the report.
    #[cfg(test)]
    pub(crate) const fn categories(&self) -> ComparePowerCategories {
        self.categories
    }

    /// The position of `stat` in the metric list.
    #[cfg(test)]
    pub(crate) fn metric_index(&self, stat: &str) -> Option<usize> {
        let (_, stats) = self.metric_stats.as_ref()?;
        stats
            .iter()
            .position(|(_, each)| each == stat)
            .map(|index| index + 1)
    }

    /// The label of the selected stat, the header of the impact column.
    pub(crate) fn stat_label(&self) -> &str {
        self.metric_stats
            .as_ref()
            .and_then(|(_, stats)| stats.iter().find(|(_, stat)| *stat == self.stat))
            .map_or("", |(label, _)| label.as_str())
    }

    fn choose_metric(&mut self, index: usize, cx: &mut Context<Self>) {
        self.stat = index
            .checked_sub(1)
            .and_then(|index| self.metric_stats.as_ref()?.1.get(index))
            .map_or_else(String::new, |(_, stat)| stat.clone());
        self.sync(cx);
    }

    fn set_category(
        &mut self,
        set: fn(&mut ComparePowerCategories, bool),
        on: bool,
        cx: &mut Context<Self>,
    ) {
        set(&mut self.categories, on);
        self.sync(cx);
    }

    fn sort_by(&mut self, column: PowerColumn, cx: &mut Context<Self>) {
        self.column = column;
        self.hovered = None;
        cx.notify();
    }

    /// The metric list of the game of the active build.
    fn sync_metrics(&mut self, game: Game, cx: &mut App) {
        if self
            .metric_stats
            .as_ref()
            .is_some_and(|(shown, _)| *shown == game)
        {
            return;
        }
        let stats: Vec<(String, String)> = power_stat_options(game)
            .into_iter()
            .filter_map(|option| match option.metric {
                pob_build::PowerMetric::Stat(stat) => Some((option.label, stat)),
                pob_build::PowerMetric::OffenseDefense => None,
            })
            .collect();
        let entries = std::iter::once(SelectEntry::option(NO_METRIC))
            .chain(
                stats
                    .iter()
                    .map(|(label, _)| SelectEntry::option(label.clone())),
            )
            .collect();
        let selected = stats
            .iter()
            .position(|(_, stat)| *stat == self.stat)
            .map_or(0, |index| index + 1);
        if selected == 0 {
            self.stat.clear();
        }
        self.metric.update(cx, |select, cx| {
            select.set_entries(entries, cx);
            select.set_selected(Some(selected), cx);
        });
        self.metric_stats = Some((game, stats));
    }

    /// Calculates the report again after a change of a build, the metric, or the categories, as
    /// upstream `RunComparePowerReport` does. A hidden view waits until it shows.
    fn sync(&mut self, cx: &mut Context<Self>) {
        if !self.active {
            return;
        }
        let model = self.model.read(cx);
        let session = model.session().read(cx);
        let Some(game) = session.build().map(|build| build.game) else {
            return;
        };
        let request = model.active().map(|index| ReportRequest {
            stat: self.stat.clone(),
            categories: self.categories,
            index,
            primary_revision: session.build_revision(),
            compared_revision: model.revision(),
        });
        self.sync_metrics(game, cx);
        if request == self.request {
            cx.notify();
            return;
        }
        self.request.clone_from(&request);
        self.hovered = None;
        let Some(request) = request.filter(|request| !request.stat.is_empty()) else {
            self.report = ReportState::Idle;
            self.task = None;
            cx.notify();
            return;
        };
        let progress = WorkProgress::new();
        self.report = ReportState::Loading {
            progress: progress.clone(),
            _redraw: cx.spawn(async move |summary, cx| {
                loop {
                    cx.background_executor().timer(PROGRESS_INTERVAL).await;
                    if summary.update(cx, |_, cx| cx.notify()).is_err() {
                        break;
                    }
                }
            }),
        };
        let ReportRequest {
            stat,
            categories,
            index,
            ..
        } = request.clone();
        let cancel = CancelToken::new();
        let token = cancel.clone();
        let work = self.model.read(cx).session().read(cx).query(
            move |session| {
                session.compare_power_report(index, &stat, categories, &token, &progress)
            },
            cx,
        );
        let task = cx.spawn(async move |summary, cx| {
            let result = work.await;
            let _ = summary.update(cx, |summary, cx| {
                if summary.request.as_ref() != Some(&request) {
                    return;
                }
                summary.task = None;
                summary.report = match result {
                    Ok(report) => ReportState::Ready(report),
                    Err(err) => ReportState::Error(err.to_string()),
                };
                cx.notify();
            });
        });
        self.task = Some(CancelableTask::new(cancel, task));
        cx.notify();
    }
}

impl Render for CompareSummary {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let model = self.model.read(cx);
        let session = model.session().read(cx);
        let (Some(primary), Some(compared)) = (session.build().cloned(), model.compared().cloned())
        else {
            return div().into_any_element();
        };
        let compared_label = model.active_label().unwrap_or_default().to_owned();
        self.sync_focus(&primary, window, cx);
        let tooltip = self.render_tooltip(&primary, &compared, window, cx);
        // The tables keep their width, so a narrow window scrolls them horizontally.
        let content = div()
            .scroll_area("compare-summary", ScrollAxes::Both, &self.scroll)
            .flex()
            .flex_col()
            .items_start()
            .size_full()
            .child(stats::render(&primary, &compared, &compared_label, cx))
            .child(self.render_report(&primary, cx))
            .children(tooltip);
        div()
            .relative()
            .flex()
            .flex_1()
            .min_h_0()
            .min_w_0()
            .child(content)
            .child(
                Scrollbar::vertical("compare-summary-scrollbar-y", &self.scroll)
                    .overlay()
                    .auto_hide(),
            )
            .child(
                Scrollbar::horizontal("compare-summary-scrollbar-x", &self.scroll)
                    .overlay()
                    .auto_hide(),
            )
            .into_any_element()
    }
}
