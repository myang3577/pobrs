//! The queries of the Calcs comparison besides the calculation of each build: the cells whose
//! breakdowns differ, and the breakdowns of the shown row for both builds. A response for an
//! older request never replaces a newer one.

use std::collections::BTreeSet;

use gpui::{Context, Entity, Task};
use pob_build::CellBreakdownView;

use super::super::ComparedBuilds;
use crate::tabs::calcs::inspection::{CalcsSource, InspectQuery};

/// The calculations of the active build and of the compared build.
pub(super) type QueryPair = (InspectQuery, InspectQuery);

/// The position of the compared build of `pair`.
const fn compared_index(pair: &QueryPair) -> Option<usize> {
    match pair.1.source {
        CalcsSource::Compared(index) => Some(index),
        CalcsSource::Active => None,
    }
}

/// The cells whose breakdowns differ between both builds (`calcRowMatchesBetweenBuilds`). Until
/// the answer for the current calculations comes, the last answer stays.
#[derive(Default)]
pub(super) struct Differences {
    requested: Option<QueryPair>,
    loaded: Option<(QueryPair, Result<BTreeSet<String>, String>)>,
    task: Option<Task<()>>,
}

impl Differences {
    /// The cells of the last answer.
    pub(super) fn differing(&self) -> &BTreeSet<String> {
        static NONE: BTreeSet<String> = BTreeSet::new();
        match &self.loaded {
            Some((_, Ok(cells))) => cells,
            _ => &NONE,
        }
    }

    /// The message of a failed query.
    pub(super) fn error(&self) -> Option<String> {
        match &self.loaded {
            Some((_, Err(message))) => Some(message.clone()),
            _ => None,
        }
    }

    /// Whether the answer for the requested calculations has not come yet.
    pub(super) fn is_loading(&self) -> bool {
        self.requested
            .as_ref()
            .is_some_and(|pair| self.loaded.as_ref().is_none_or(|(at, _)| at != pair))
    }

    /// Asks for the cells of `pair`. `None` stops asking.
    pub(super) fn request<V: 'static>(
        &mut self,
        model: &Entity<ComparedBuilds>,
        pair: Option<QueryPair>,
        cx: &mut Context<V>,
        get: fn(&mut V) -> &mut Self,
    ) {
        if self.requested == pair {
            return;
        }
        self.requested.clone_from(&pair);
        let Some((pair, index)) = pair.and_then(|pair| compared_index(&pair).map(|i| (pair, i)))
        else {
            self.task = None;
            return;
        };
        let (own, other) = (pair.0.target.clone(), pair.1.target.clone());
        let fetch = model.read(cx).session().read(cx).query(
            move |workbench| workbench.compare_calcs_differences(index, &own, &other),
            cx,
        );
        self.task = Some(cx.spawn(async move |view, cx| {
            let result = fetch
                .await
                .map(|cells| cells.into_iter().collect())
                .map_err(|err| err.to_string());
            let _ = view.update(cx, |view, cx| {
                let differences = get(view);
                if differences.requested.as_ref() == Some(&pair) {
                    differences.loaded = Some((pair, result));
                    cx.notify();
                }
            });
        }));
    }
}

/// The breakdowns of one cell for both builds.
#[derive(Debug, Clone, Default, PartialEq)]
pub(in crate::tabs::compare) struct CellBreakdowns {
    /// Breakdown of the active build.
    pub(in crate::tabs::compare) primary: Option<CellBreakdownView>,
    /// Breakdown of the compared build.
    pub(in crate::tabs::compare) compared: Option<CellBreakdownView>,
}

type BreakdownKey = (QueryPair, String);

/// The breakdowns of the shown row for both builds.
#[derive(Default)]
pub(in crate::tabs::compare) struct RowBreakdowns {
    requested: Option<BreakdownKey>,
    loaded: Option<(BreakdownKey, CellBreakdowns)>,
    task: Option<Task<()>>,
}

impl RowBreakdowns {
    /// The breakdowns of the requested cell. Empty while they load.
    pub(in crate::tabs::compare) fn shown(&self) -> CellBreakdowns {
        match (&self.loaded, &self.requested) {
            (Some((at, breakdowns)), Some(requested)) if at == requested => breakdowns.clone(),
            _ => CellBreakdowns::default(),
        }
    }

    /// Asks for the breakdowns of the cell of `key` in both calculations. `None` stops asking.
    pub(super) fn request<V: 'static>(
        &mut self,
        model: &Entity<ComparedBuilds>,
        key: Option<BreakdownKey>,
        cx: &mut Context<V>,
        get: fn(&mut V) -> &mut Self,
    ) {
        if self.requested == key {
            return;
        }
        self.requested.clone_from(&key);
        let Some(key) = key else {
            self.task = None;
            return;
        };
        let ((own, other), cell) = key.clone();
        let fetch = model.read(cx).session().read(cx).query(
            move |workbench| {
                let breakdown = |query: &InspectQuery| {
                    query
                        .source
                        .inspect(workbench, &query.target, Some(&cell))
                        .map(|view| view.cell_breakdown)
                };
                Ok(CellBreakdowns {
                    primary: breakdown(&own)?,
                    compared: breakdown(&other)?,
                })
            },
            cx,
        );
        self.task = Some(cx.spawn(async move |view, cx| {
            let breakdowns = fetch.await.unwrap_or_default();
            let _ = view.update(cx, |view, cx| {
                let rows = get(view);
                if rows.requested.as_ref() == Some(&key) {
                    rows.loaded = Some((key, breakdowns));
                    cx.notify();
                }
            });
        }));
    }
}
