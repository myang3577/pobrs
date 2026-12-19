//! The ranking of the anoint notables by the change of a stat. A typed search waits a moment
//! before it ranks, and the list keeps the last result of the same stat while a new one comes.

use std::time::Duration;

use gpui::Context;
use pob_build::{AnointRankEntry, AnointRankResult, CancelToken, PowerStat};

use super::AnointDialog;
use crate::session::CancelableTask;

/// The delay after a typed search before the ranking.
const SEARCH_DELAY: Duration = Duration::from_millis(200);

/// The stat, the anoint slot, the search, and the build revision of a ranking.
pub(super) type RankKey = (PowerStat, usize, String, u64);

/// A finished ranking.
struct Ranked {
    key: RankKey,
    result: Result<AnointRankResult, String>,
}

/// The ranking of the dialog.
#[derive(Default)]
pub(super) struct AnointRanking {
    /// The ranking that runs, and its task.
    pending: Option<(RankKey, CancelableTask)>,
    done: Option<Ranked>,
}

impl AnointRanking {
    /// Stops the ranking.
    pub(super) fn clear(&mut self) {
        self.pending = None;
    }

    /// Whether a ranking runs.
    pub(super) fn loading(&self) -> bool {
        self.pending.is_some()
    }

    /// The error of the last ranking, unless a new one runs.
    pub(super) fn error(&self) -> Option<&str> {
        if self.pending.is_some() {
            return None;
        }
        self.done
            .as_ref()?
            .result
            .as_ref()
            .err()
            .map(String::as_str)
    }

    /// The ranked notables: of the last ranking, or of the last ranking of the same stat while a
    /// new one runs.
    pub(super) fn entries(&self) -> &[AnointRankEntry] {
        let Some(done) = &self.done else {
            return &[];
        };
        if let Some((key, _)) = &self.pending
            && key.0 != done.key.0
        {
            return &[];
        }
        done.result
            .as_ref()
            .map_or(&[], |result| result.entries.as_slice())
    }

    /// Ranks for `key`, unless that ranking is done or runs. A `typed` search waits a moment.
    pub(super) fn request(
        dialog: &mut AnointDialog,
        key: RankKey,
        typed: bool,
        cx: &mut Context<AnointDialog>,
    ) {
        let this = &mut dialog.ranking;
        if this.pending.as_ref().is_some_and(|(at, _)| *at == key) {
            return;
        }
        if this.done.as_ref().is_some_and(|done| done.key == key) {
            this.pending = None;
            return;
        }
        this.clear();
        let session = dialog.session.clone();
        let cancel = CancelToken::new();
        let token = cancel.clone();
        let request = key.clone();
        let task = cx.spawn(async move |dialog, cx| {
            if typed {
                cx.background_executor().timer(SEARCH_DELAY).await;
            }
            let (stat, slot, query, _) = request.clone();
            let trimmed = query.trim().to_owned();
            let task = session.read_with(cx, |session, cx| {
                session.query(
                    move |session| {
                        let query = (!trimmed.is_empty()).then_some(trimmed.as_str());
                        session.rank_anoints(stat, slot, query, &token)
                    },
                    cx,
                )
            });
            let result = task.await.map_err(|error| error.to_string());
            let _ = dialog.update(cx, |dialog, cx| {
                let ranking = &mut dialog.ranking;
                if ranking
                    .pending
                    .as_ref()
                    .is_some_and(|(at, _)| *at == request)
                {
                    ranking.pending = None;
                    ranking.done = Some(Ranked {
                        key: request,
                        result,
                    });
                    dialog.refresh_ingredients(cx);
                    cx.notify();
                }
            });
        });
        dialog.ranking.pending = Some((key, CancelableTask::new(cancel, task)));
    }
}
