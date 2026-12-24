//! The list of the best passives in the panel of the tree page: its options, its rows, and the
//! row that the user selected.

mod focus;
mod list;
pub(crate) mod rows;

use gpui::{App, Context, FocusHandle, IntoElement, ScrollHandle};
use pob_build::PowerMetric;
use rubigo::{Menu, MenuItem};

pub(crate) use self::list::PowerListActions;
use self::rows::{PowerReportFilter, PowerReportRow, PowerSort, RowId};
use crate::widgets::context_menu::{join_groups, view_action};
use crate::widgets::input::focus_within::FocusTargets;

/// The number of rows that the list shows at first, and that `Show more` adds.
const ROW_STEP: usize = 40;

/// The selected row, with the allocation of its passive at that time. A change of the allocation
/// ends the selection, also after an undo.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct FocusedRow {
    row: RowId,
    allocated: bool,
}

/// The rows of the list depend on these values.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct RowsKey {
    /// The count of the results and the revision of the shown tree.
    source: (u64, u64),
    has_result: bool,
    options: ListOptions,
}

/// The choices of the options menu.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct ListOptions {
    pub(crate) filter: PowerReportFilter,
    pub(crate) sort: PowerSort,
    pub(crate) show_masteries: bool,
}

impl Default for ListOptions {
    fn default() -> Self {
        Self {
            filter: PowerReportFilter::default(),
            sort: PowerSort::default(),
            show_masteries: true,
        }
    }
}

/// The state of the list of the best passives.
pub(crate) struct PowerReportState {
    options: ListOptions,
    rows: Vec<PowerReportRow>,
    rows_key: Option<RowsKey>,
    /// The number of rows that show.
    row_limit: usize,
    focused: Option<FocusedRow>,
    hovered: Option<u32>,
    scope: (u64, PowerMetric, bool),
    scroll_handle: ScrollHandle,
    /// The keyboard focus of the rows, whose page keys scroll them.
    rows_focus: FocusHandle,
    row_focus: FocusTargets<RowId>,
}

impl PowerReportState {
    pub(crate) fn new(cx: &App) -> Self {
        Self {
            options: ListOptions::default(),
            rows: Vec::new(),
            rows_key: None,
            row_limit: ROW_STEP,
            focused: None,
            hovered: None,
            scope: (0, PowerMetric::OffenseDefense, false),
            scroll_handle: ScrollHandle::new(),
            rows_focus: cx.focus_handle(),
            row_focus: FocusTargets::default(),
        }
    }

    /// The passive of the selected row, which has a ring on the tree.
    #[must_use]
    pub(crate) fn focused_node(&self) -> Option<u32> {
        self.focused.map(|focused| focused.row.node_id)
    }

    /// The passive whose path the tree shows: the hovered row, else the selected row.
    #[must_use]
    pub(crate) fn previewed_node(&self) -> Option<u32> {
        self.hovered.or_else(|| self.focused_node())
    }

    /// The passive of the hovered row.
    #[must_use]
    pub(crate) const fn hovered_node(&self) -> Option<u32> {
        self.hovered
    }

    /// Selects `row`, whose passive is `allocated` now.
    pub(crate) const fn set_focused(&mut self, row: RowId, allocated: bool) {
        self.focused = Some(FocusedRow { row, allocated });
    }

    pub(crate) const fn set_hovered(&mut self, node_id: Option<u32>) {
        self.hovered = node_id;
    }

    /// Ends the selection, for example on Escape.
    pub(crate) const fn clear_focus(&mut self) -> bool {
        self.focused.take().is_some()
    }

    /// Ends the hover when other rows show.
    pub(crate) const fn clear_hover(&mut self) {
        self.hovered = None;
    }

    /// Ends the selection and the hover when the build, the stat, the list, or the allocation of
    /// the selected passive changes.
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
            self.row_limit = ROW_STEP;
            self.focused = None;
            self.hovered = None;
        }
        if let Some(focus) = self.focused
            && is_allocated(focus.row.node_id) != focus.allocated
        {
            self.focused = None;
        }
    }

    /// Builds the rows again with `build` when the results, the tree, or the options changed.
    /// `source` is the count of the results and the revision of the shown tree, and `has_result`
    /// tells whether there is a result to list.
    pub(crate) fn sync_rows(
        &mut self,
        source: (u64, u64),
        has_result: bool,
        build: impl FnOnce(ListOptions) -> Vec<PowerReportRow>,
    ) {
        let key = RowsKey {
            source,
            has_result,
            options: self.options,
        };
        if self.rows_key != Some(key) {
            self.rows_key = Some(key);
            self.rows = build(self.options);
        }
    }

    /// The rows that show now.
    pub(crate) fn shown_rows(&self) -> &[PowerReportRow] {
        &self.rows[..self.rows.len().min(self.row_limit)]
    }

    pub(crate) fn set_options(&mut self, options: ListOptions) {
        self.options = options;
        self.row_limit = ROW_STEP;
        self.scroll_handle.set_offset(gpui::Point::default());
    }

    pub(crate) const fn options(&self) -> ListOptions {
        self.options
    }

    /// The menu with the order and the filters of the list.
    pub(crate) fn render_options<V: 'static>(
        &self,
        access: fn(&mut V) -> &mut Self,
        cx: &Context<V>,
    ) -> impl IntoElement + use<V> {
        let options = self.options;
        let view = cx.entity().downgrade();
        Menu::new("power-list-options", "Options", move |_, _| {
            let entry = |label: &'static str, checked: bool, next: ListOptions| {
                view_action(label, &view, move |view: &mut V, _, cx| {
                    access(view).set_options(next);
                    cx.notify();
                })
                .checked(checked)
            };
            let sorts = PowerSort::ALL.map(|(sort, label)| {
                entry(label, sort == options.sort, ListOptions { sort, ..options })
            });
            let filters = PowerReportFilter::ALL.map(|(filter, label)| {
                entry(
                    label,
                    filter == options.filter,
                    ListOptions { filter, ..options },
                )
            });
            let masteries: MenuItem = entry(
                "Masteries",
                options.show_masteries,
                ListOptions {
                    show_masteries: !options.show_masteries,
                    ..options
                },
            );
            join_groups([sorts.into(), filters.into(), vec![masteries]])
        })
    }
}
