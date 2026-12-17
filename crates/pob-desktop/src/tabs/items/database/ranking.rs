//! The sort of the unique items by the change of a stat: the calculation ranks the shown items
//! in requests of 32, after a short delay, so a new filter stops the ranking early.

use std::sync::Arc;
use std::time::Duration;

use gpui::Context;
use pob_workbench::WorkbenchError;
use pob_workbench::views::items::database::DatabaseKind;

use super::{DatabaseBrowser, ListState};

/// Items of one request.
const REQUEST_SIZE: usize = 32;
/// Delay before a request, so typing in the search does not rank each text.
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
        result: Result<Vec<Option<f64>>, WorkbenchError>,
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
        self.refilter(kind, cx);
    }

    /// Ranks the next shown items of `kind` that have no change of the sort stat yet.
    pub(super) fn rank(&mut self, kind: DatabaseKind, cx: &mut Context<Self>) {
        let Some((key, texts)) = self.next_request(kind) else {
            self.rank_tasks.remove(&kind);
            return;
        };
        let store = self.store.clone();
        let task = cx.spawn(async move |this, cx| {
            cx.background_executor().timer(DELAY).await;
            let request = texts.clone();
            let stat = key.1.clone();
            let query = store.read_with(cx, |store, cx| {
                store.query(move |wb| wb.rank_items(&stat, request, None), cx)
            });
            let result = query.await;
            let _ = this.update(cx, |this, cx| {
                this.take_ranks(kind, &key, texts, result, cx);
            });
        });
        self.rank_tasks.insert(kind, task);
    }
}
