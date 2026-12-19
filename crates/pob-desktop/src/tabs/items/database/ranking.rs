//! The sort of the unique items by the change of a stat: the calculation ranks the listed items
//! in requests of 32 while the database shows. A new filter or a hidden database cancels the
//! running request.

use std::sync::Arc;
use std::time::Duration;

use gpui::Context;
use pob_build::CancelToken;
use pob_session::SessionError;
use pob_session::views::items::database::DatabaseKind;

use super::{DatabaseBrowser, ListState};
use crate::session::CancelableTask;

/// Items of one request.
const REQUEST_SIZE: usize = 32;
/// Delay before the first request after a change of the filters or the build, so typing in the
/// search does not rank each text.
const DELAY: Duration = Duration::from_millis(250);

/// The build revision and the stat of a ranking.
type RankKey = (u64, String);

impl DatabaseBrowser {
    /// The key and the texts of the next request of `kind`, or `None` when nothing is left to rank.
    fn next_request(&mut self, kind: DatabaseKind) -> Option<(RankKey, Vec<String>)> {
        let revision = self.revision;
        let Some(ListState::Ready(items)) = self.lists.get(&kind) else {
            return None;
        };
        let items = Arc::clone(items);
        let picker = self.pickers.get_mut(&kind)?;
        let stat = picker.effective_sort().to_owned();
        let key = (revision, stat.clone());
        if picker.changes_key != key {
            picker.changes.clear();
            picker.sort_error = None;
            picker.changes_key = key.clone();
        }
        if stat.is_empty() || picker.sort_error.is_some() {
            return None;
        }
        let texts: Vec<String> = picker
            .rows
            .iter()
            .map(|&row| &items[row].raw)
            .filter(|raw| !picker.changes.contains_key(*raw))
            .take(REQUEST_SIZE)
            .cloned()
            .collect();
        (!texts.is_empty()).then_some((key, texts))
    }

    /// Keeps the changes of `texts` from `result`, when the ranking of `kind` is still `key`.
    fn take_ranks(
        &mut self,
        kind: DatabaseKind,
        key: &RankKey,
        texts: Vec<String>,
        result: Result<Vec<Option<f64>>, SessionError>,
        cx: &mut Context<Self>,
    ) {
        let Some(picker) = self.pickers.get_mut(&kind) else {
            return;
        };
        if picker.changes_key != *key {
            return;
        }
        match result {
            Ok(values) => {
                for (at, text) in texts.into_iter().enumerate() {
                    picker
                        .changes
                        .insert(text, values.get(at).copied().flatten());
                }
            }
            Err(error) => picker.sort_error = Some(error.to_string()),
        }
        self.resort(kind, cx);
        self.rank(kind, false, cx);
    }

    /// Ranks the next listed items of `kind` that have no change of the sort stat yet, while the
    /// database shows. `delay` waits before the request.
    pub(super) fn rank(&mut self, kind: DatabaseKind, delay: bool, cx: &mut Context<Self>) {
        if !self.shown_kinds.contains(&kind) {
            self.rank_tasks.remove(&kind);
            return;
        }
        let Some((key, texts)) = self.next_request(kind) else {
            self.rank_tasks.remove(&kind);
            return;
        };
        let session = self.session.clone();
        let cancel = CancelToken::new();
        let token = cancel.clone();
        let task = cx.spawn(async move |this, cx| {
            if delay {
                cx.background_executor().timer(DELAY).await;
            }
            let request = texts.clone();
            let stat = key.1.clone();
            let query = session.read_with(cx, |session, cx| {
                session.query(
                    move |session| session.rank_items(&stat, request, None, &token),
                    cx,
                )
            });
            let result = query.await;
            let _ = this.update(cx, |this, cx| {
                this.take_ranks(kind, &key, texts, result, cx);
            });
        });
        self.rank_tasks
            .insert(kind, CancelableTask::new(cancel, task));
    }

    /// Sets the databases that show. A database that no longer shows stops its ranking, and one
    /// that shows again continues it after the delay, as the build may have changed meanwhile.
    pub(super) fn set_shown(&mut self, kinds: Vec<DatabaseKind>, cx: &mut Context<Self>) {
        if kinds == self.shown_kinds {
            return;
        }
        let added: Vec<DatabaseKind> = kinds
            .iter()
            .filter(|kind| !self.shown_kinds.contains(kind))
            .copied()
            .collect();
        self.rank_tasks.retain(|kind, _| kinds.contains(kind));
        self.shown_kinds = kinds;
        for kind in added {
            self.rank(kind, true, cx);
        }
    }

    /// Whether a ranking request of `kind` waits or runs.
    #[must_use]
    pub fn is_ranking(&self, kind: DatabaseKind) -> bool {
        self.rank_tasks.contains_key(&kind)
    }
}
