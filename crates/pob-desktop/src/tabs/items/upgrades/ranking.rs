//! The change of the damage, of the hit pool, and of the sort stat that each listed item makes.
//! The calculation runs in the background in requests of 32 items while the page shows the list.
//! A new filter, a new build, or a hidden list cancels the running request.

use std::collections::HashMap;
use std::time::Duration;

use gpui::Context;
use pob_build::{CancelToken, ItemRanking, RankingPlace};
use pob_session::SessionError;
use pob_session::views::items::database::upgrades::{DAMAGE_STAT, HIT_POOL_STAT};

use super::UpgradeBrowser;
use super::filters::{SlotFilter, UpgradeSort};
use crate::session::CancelableTask;

/// Items of one request.
const REQUEST_SIZE: usize = 32;
/// Delay before the first request after a change of the filters or the build, so that typing in
/// the search does not calculate each text.
const DELAY: Duration = Duration::from_millis(250);

/// What the changes are for.
#[derive(Debug, Clone, PartialEq, Eq)]
struct RankKey {
    revision: u64,
    place: RankingPlace,
    stats: Vec<String>,
}

/// The changes of each stat of the list, by item text.
type Changes = HashMap<String, Vec<Option<f64>>>;

/// The calculated changes of the listed items.
#[derive(Default)]
pub(super) struct Ranking {
    key: Option<RankKey>,
    /// The value of each stat without a change.
    before: Vec<f64>,
    changes: Changes,
    /// The changes for the build before its last edit, which keep the order of the list until the
    /// new changes are there.
    previous: Changes,
    pub(super) error: Option<String>,
    task: Option<CancelableTask>,
}

impl Ranking {
    /// The stats of the columns.
    pub(super) fn stats(&self) -> &[String] {
        self.key.as_ref().map_or(&[], |key| &key.stats)
    }

    /// The value without a change, and the change of the stat in `column`, of an item.
    pub(super) fn change(&self, raw: &str, column: usize) -> Option<(f64, f64)> {
        let change = self.changes.get(raw)?.get(column).copied().flatten()?;
        Some((*self.before.get(column)?, change))
    }

    /// The change that sorts the item: the one of the build before the edit until the new one is
    /// there.
    pub(super) fn order_change(&self, raw: &str, column: usize) -> Option<f64> {
        let changes = self.changes.get(raw).or_else(|| self.previous.get(raw))?;
        changes.get(column).copied().flatten()
    }

    /// Whether the calculation found that the item fits.
    pub(super) fn fits(&self, raw: &str) -> bool {
        self.changes
            .get(raw)
            .is_some_and(|changes| changes.iter().any(Option::is_some))
    }

    /// Whether the calculation did not find that the item does not fit.
    pub(super) fn can_fit(&self, raw: &str) -> bool {
        !self.changes.contains_key(raw) || self.fits(raw)
    }

    /// Whether the item has its changes.
    pub(super) fn is_known(&self, raw: &str) -> bool {
        self.changes.contains_key(raw)
    }

    /// Stops the running request.
    pub(super) fn stop(&mut self) {
        self.task = None;
    }
}

impl UpgradeBrowser {
    /// The column of the sort stat. `None` while the names sort the list.
    pub(super) fn sort_column(&self) -> Option<usize> {
        let UpgradeSort::Stat(sort) = &self.filters.sort else {
            return None;
        };
        self.ranking.stats().iter().position(|stat| stat == sort)
    }

    /// Drops the changes that are for another build, place, or stat.
    pub(super) fn update_ranking_key(&mut self) {
        let place = match (&self.filters.slot, &self.place) {
            (SlotFilter::Selected, Some(place)) => RankingPlace::Exact(place.slot.clone()),
            _ => RankingPlace::Fitting(None),
        };
        let mut stats = vec![DAMAGE_STAT.to_owned(), HIT_POOL_STAT.to_owned()];
        if let UpgradeSort::Stat(sort) = &self.filters.sort
            && !stats.contains(sort)
        {
            stats.push(sort.clone());
        }
        let key = RankKey {
            revision: self.revision,
            place,
            stats,
        };
        let ranking = &mut self.ranking;
        let Some(old) = ranking.key.replace(key.clone()) else {
            return;
        };
        if old == key {
            return;
        }
        let changes = std::mem::take(&mut ranking.changes);
        let same_list = old.place == key.place && old.stats == key.stats;
        if !same_list {
            ranking.previous.clear();
        } else if !changes.is_empty() {
            ranking.previous = changes;
        }
        ranking.before.clear();
        ranking.error = None;
        ranking.task = None;
    }

    /// The texts of the next request: of every listed item while a stat sorts the list, else only
    /// of the drawn rows.
    fn next_request(&self, cx: &Context<Self>) -> Option<(RankKey, Vec<String>)> {
        let key = self.ranking.key.clone()?;
        let can_rank = self.shown
            && self.loaded
            && self.ranking.error.is_none()
            && self.session.read(cx).build().is_some();
        if !can_rank {
            return None;
        }
        let rows = if self.sort_column().is_some() {
            &self.rows[..]
        } else {
            self.rows.get(self.area.drawn.clone()).unwrap_or_default()
        };
        let texts: Vec<String> = rows
            .iter()
            .filter_map(|row| Some(&self.item(*row)?.item.raw))
            .filter(|raw| !self.ranking.is_known(raw))
            .take(REQUEST_SIZE)
            .cloned()
            .collect();
        (!texts.is_empty()).then_some((key, texts))
    }

    /// Keeps the changes of `texts` from `result`, when the list still needs `key`.
    fn take_ranks(
        &mut self,
        key: &RankKey,
        texts: Vec<String>,
        result: Result<ItemRanking, SessionError>,
        cx: &mut Context<Self>,
    ) {
        if self.ranking.key.as_ref() != Some(key) {
            return;
        }
        match result {
            Ok(ranks) => {
                self.ranking.before = ranks.before;
                self.ranking
                    .changes
                    .extend(texts.into_iter().zip(ranks.changes));
            }
            Err(error) => self.ranking.error = Some(error.to_string()),
        }
        self.resort(cx);
        self.rank(false, cx);
    }

    /// Calculates the next listed items that have no changes yet. `delay` waits before the
    /// request.
    pub(super) fn rank(&mut self, delay: bool, cx: &mut Context<Self>) {
        let Some((key, texts)) = self.next_request(cx) else {
            self.ranking.stop();
            return;
        };
        let session = self.session.clone();
        let cancel = CancelToken::new();
        let token = cancel.clone();
        let task = cx.spawn(async move |this, cx| {
            if delay {
                cx.background_executor().timer(DELAY).await;
            }
            let (request, stats, place) = (texts.clone(), key.stats.clone(), key.place.clone());
            let query = session.read_with(cx, |session, cx| {
                session.query(
                    move |session| {
                        let stats: Vec<&str> = stats.iter().map(String::as_str).collect();
                        session.rank_items(&stats, request, place, &token)
                    },
                    cx,
                )
            });
            let result = query.await;
            let _ = this.update(cx, |this, cx| this.take_ranks(&key, texts, result, cx));
        });
        self.ranking.task = Some(CancelableTask::new(cancel, task));
    }

    /// Starts the calculation of a list that shows again, or of rows that were not drawn before.
    pub(super) fn rank_drawn(&mut self, cx: &mut Context<Self>) {
        let was_shown = std::mem::replace(&mut self.shown, true);
        if !was_shown || self.ranking.task.is_none() {
            self.rank(true, cx);
        }
    }

    /// Whether a request waits or runs.
    #[must_use]
    pub const fn is_ranking(&self) -> bool {
        self.ranking.task.is_some()
    }

    /// How many of the listed items have their changes, while a stat sorts the list.
    pub(super) fn progress(&self) -> Option<(usize, usize)> {
        self.sort_column().filter(|_| self.is_ranking())?;
        let known = self
            .rows
            .iter()
            .filter_map(|row| self.item(*row))
            .filter(|item| self.ranking.is_known(&item.item.raw))
            .count();
        Some((known, self.rows.len()))
    }

    /// The first row, when it has the largest gain of the sort stat of all listed items.
    pub(super) fn best(&self) -> Option<usize> {
        let column = self.sort_column()?;
        if self.is_ranking() || self.ranking.error.is_some() {
            return None;
        }
        let first = self.item(*self.rows.first()?)?;
        let (_, change) = self.ranking.change(&first.item.raw, column)?;
        (change > 0.0).then_some(0)
    }
}
