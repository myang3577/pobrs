//! Revision-scoped, cancelable background DPS ranking for [`super::GemSelect`].

use gpui::{App, Context};
use pob_build::{CancelToken, GemRankEntry, GemRankStat};
use pob_session::views::skill_views::options::sort_field_rank_stat;

use super::GemSelect;
use crate::session::CancelableTask;

/// Build revision, slot, and stat that a cached gem ranking belongs to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct GemRankingKey {
    pub(super) build_generation: u64,
    pub(super) build_revision: u64,
    pub(super) group_index: usize,
    pub(super) gem_index: usize,
    pub(super) stat: GemRankStat,
}

/// Ranking entries and in-flight cancelable task owned by a [`GemSelect`].
#[derive(Default)]
pub(super) struct GemRankingState {
    /// Key of the current ranking: in flight (`loading == true`) or ready (`loading == false`).
    pub(super) key: Option<GemRankingKey>,
    pub(super) entries: Vec<GemRankEntry>,
    /// Whether the ranking of the open list runs.
    pub(super) loading: bool,
    pub(super) task: Option<CancelableTask>,
}

impl GemRankingState {
    /// Clears cached ranking entries and cancels any running background task.
    pub(super) fn clear(&mut self) {
        self.key = None;
        self.entries.clear();
        self.loading = false;
        self.task = None;
    }

    /// Whether a completed ranking for `expected` is ready.
    pub(super) fn is_ready(&self, expected: Option<GemRankingKey>) -> bool {
        !self.loading && expected.is_some() && self.key == expected
    }

    /// Returns ranking entries only when a completed ranking matches `expected`.
    pub(super) fn entries_for(&self, expected: Option<GemRankingKey>) -> &[GemRankEntry] {
        if self.is_ready(expected) {
            &self.entries
        } else {
            &[]
        }
    }
}

impl GemSelect {
    /// Current build revision, slot, and stat key for ranking this list.
    pub(super) fn current_ranking_key(&self, cx: &App) -> Option<GemRankingKey> {
        let session = self.session.read(cx);
        let build = session.build()?;
        Some(GemRankingKey {
            build_generation: session.build_generation(),
            build_revision: session.build_revision(),
            group_index: self.group_index,
            gem_index: self.gem_index,
            stat: sort_field_rank_stat(build.gem_options.sort_gems_by_dps_field),
        })
    }

    /// Starts a cancelable background DPS ranking for the current slot and build revision.
    pub(super) fn start_ranking(&mut self, cx: &mut Context<Self>) {
        self.ranking.clear();
        let Some(key) = self.current_ranking_key(cx) else {
            return;
        };
        let cancel = CancelToken::new();
        let token = cancel.clone();
        self.ranking.key = Some(key);
        self.ranking.loading = true;
        let query = self.session.read(cx).query(
            move |session| session.rank_gems(key.group_index, key.gem_index, key.stat, &token),
            cx,
        );
        let task = cx.spawn(async move |this, cx| {
            let result = query.await;
            let _ = this.update(cx, |select, cx| {
                if !select.is_open() || select.current_ranking_key(cx) != Some(key) {
                    return;
                }
                select.ranking.loading = false;
                if let Ok(ranking) = result {
                    select.ranking.key = Some(key);
                    select.ranking.entries = ranking.entries;
                    select.rebuild_filtered(cx);
                    let moved = select
                        .highlighted
                        .and_then(|row| select.option_at(row))
                        .is_some_and(|gem| !select.is_current(gem));
                    if !select.searches() && !moved {
                        select.highlight_default(cx);
                    }
                    select.refresh_choice_preview(cx);
                }
                cx.notify();
            });
        });
        self.ranking.task = Some(CancelableTask::new(cancel, task));
    }

    /// Cancel token of the running DPS ranking task, if any.
    #[cfg(test)]
    pub(crate) fn running_ranking_cancel_token(&self) -> Option<CancelToken> {
        let task = self.ranking.task.as_ref()?;
        Some(task.cancel_token().clone())
    }
}
