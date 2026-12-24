//! The item texts after the candidates of a modifier dialog, and their sort by the change of a
//! stat. The calculation ranks the texts in requests of 32 after a short delay, and the dialog
//! sorts again after each request, as the unique item list does.

use std::collections::HashMap;
use std::time::Duration;

use gpui::{Context, Entity, Task};
use pob_build::{CancelToken, ItemAffixPreviews, ItemRanking, RankingPlace};
use pob_session::views::items::mod_dialogs::ModPreviews;
use pob_session::{BuildSession, SessionError};

use crate::session::{CancelableTask, SessionController};

/// Texts of one ranking request.
const REQUEST_SIZE: usize = 32;
/// Delay before the first ranking request of a stat, so a quick change of the choices does not
/// rank each one.
const DELAY: Duration = Duration::from_millis(250);

/// The build revision and the candidate keys of a preview request.
type PreviewKey = (u64, Vec<String>);

/// The build revision, the stat, and the slot of a ranking.
type RankKey = (u64, String, Option<String>);

/// The previews of the candidates of dialog `V` and the changes of the sort stat of their texts.
pub(in crate::tabs::items) struct ModRanking<V> {
    session: Entity<SessionController>,
    /// Finds the ranking in the dialog.
    access: fn(&mut V) -> &mut Self,
    /// Tells the dialog that previews or changes came.
    changed: fn(&mut V, &mut Context<V>),
    request: Option<PreviewKey>,
    previews: ModPreviews,
    previews_key: Option<PreviewKey>,
    stat: String,
    changes: HashMap<String, Option<f64>>,
    changes_key: Option<RankKey>,
    error: Option<String>,
    preview_task: Option<Task<()>>,
    rank_task: Option<CancelableTask>,
}

impl<V: 'static> ModRanking<V> {
    /// The ranking of the dialog that `access` finds it in. `changed` runs when previews or
    /// changes come.
    pub(in crate::tabs::items) fn new(
        session: Entity<SessionController>,
        access: fn(&mut V) -> &mut Self,
        changed: fn(&mut V, &mut Context<V>),
    ) -> Self {
        Self {
            session,
            access,
            changed,
            request: None,
            previews: ModPreviews::default(),
            previews_key: None,
            stat: String::new(),
            changes: HashMap::new(),
            changes_key: None,
            error: None,
            preview_task: None,
            rank_task: None,
        }
    }

    /// The item text after candidate `key`, once its preview is there.
    pub(in crate::tabs::items) fn text(&self, key: &str) -> Option<&str> {
        self.previews.text(key)
    }

    /// The slot used to compare the candidate item texts.
    pub(super) fn slot(&self) -> Option<&str> {
        self.previews.slot.as_deref()
    }

    /// The change of the sort stat after candidate `key`. Candidates without one sort last.
    pub(in crate::tabs::items) fn score(&self, key: &str) -> f64 {
        self.previews.score(key, &self.changes)
    }

    /// The sort stat. Empty keeps the order of the candidates.
    pub(in crate::tabs::items) fn stat(&self) -> &str {
        &self.stat
    }

    /// Whether the dialog sorts by a stat.
    pub(in crate::tabs::items) const fn sorting(&self) -> bool {
        !self.stat.is_empty()
    }

    /// The error of the last ranking request.
    pub(in crate::tabs::items) fn error(&self) -> Option<&str> {
        self.error.as_deref()
    }

    /// Asks for the item text after each of `keys` with `query`, unless the texts of the same keys
    /// at the same build revision are there or on the way.
    pub(in crate::tabs::items) fn request(
        &mut self,
        keys: Vec<String>,
        query: impl FnOnce(&BuildSession, &[String]) -> Result<ItemAffixPreviews, SessionError>
        + Send
        + 'static,
        cx: &mut Context<V>,
    ) {
        let key = (self.session.read(cx).build_revision(), keys);
        if self.request.as_ref() == Some(&key) {
            return;
        }
        self.request = Some(key.clone());
        if key.1.is_empty() {
            self.previews = ModPreviews::default();
            self.previews_key = Some(key);
            self.preview_task = None;
            self.rank(cx);
            return;
        }
        let (session, access, changed) = (self.session.clone(), self.access, self.changed);
        self.preview_task = Some(cx.spawn(async move |view, cx| {
            let keys = key.1.clone();
            let task = session.read_with(cx, |session, cx| {
                session.query(move |session| query(session, &keys), cx)
            });
            // Without previews the candidates keep their order and show no card.
            let Ok(previews) = task.await else {
                return;
            };
            let _ = view.update(cx, |view, cx| {
                let ranking = access(view);
                if ranking.request.as_ref() != Some(&key) {
                    return;
                }
                ranking.previews = ModPreviews::new(&key.1, previews);
                ranking.previews_key = Some(key);
                ranking.rank(cx);
                changed(view, cx);
                cx.notify();
            });
        }));
    }

    /// Sorts the candidates by the change of `stat`, or keeps their order for an empty stat.
    pub(in crate::tabs::items) fn set_stat(&mut self, stat: String, cx: &mut Context<V>) {
        if self.stat != stat {
            self.stat = stat;
            self.rank(cx);
        }
    }

    /// The key and the texts of the next ranking request, or `None` when nothing is left to rank.
    fn next_request(&mut self) -> Option<(RankKey, Vec<String>)> {
        let (revision, keys) = self.previews_key.clone()?;
        let key = (revision, self.stat.clone(), self.previews.slot.clone());
        if self.changes_key.as_ref() != Some(&key) {
            self.changes.clear();
            self.error = None;
            self.changes_key = Some(key.clone());
        }
        if self.stat.is_empty() || self.error.is_some() {
            return None;
        }
        let texts: Vec<String> = self
            .previews
            .texts_of(&keys)
            .into_iter()
            .filter(|text| !self.changes.contains_key(text))
            .take(REQUEST_SIZE)
            .collect();
        (!texts.is_empty()).then_some((key, texts))
    }

    /// Keeps the changes of `texts` from `result`, when the ranking is still `key`.
    fn take_ranks(
        &mut self,
        key: &RankKey,
        texts: Vec<String>,
        result: Result<ItemRanking, SessionError>,
    ) -> bool {
        if self.changes_key.as_ref() != Some(key) {
            return false;
        }
        match result {
            Ok(ranking) => {
                let changes = ranking.changes.into_iter();
                let changes = changes.map(|changes| changes.first().copied().flatten());
                self.changes.extend(texts.into_iter().zip(changes));
            }
            Err(error) => self.error = Some(error.to_string()),
        }
        true
    }

    /// Ranks the next texts that have no change of the sort stat yet.
    fn rank(&mut self, cx: &mut Context<V>) {
        let Some((key, texts)) = self.next_request() else {
            self.rank_task = None;
            return;
        };
        let delay = self.changes.is_empty();
        let (session, access, changed) = (self.session.clone(), self.access, self.changed);
        let cancel = CancelToken::new();
        let token = cancel.clone();
        let task = cx.spawn(async move |view, cx| {
            if delay {
                cx.background_executor().timer(DELAY).await;
            }
            let (stat, slot, request) = (key.1.clone(), key.2.clone(), texts.clone());
            let query = session.read_with(cx, |session, cx| {
                session.query(
                    move |session| {
                        let place = RankingPlace::Fitting(slot);
                        session.rank_items(&[&stat], request, place, &token)
                    },
                    cx,
                )
            });
            let result = query.await;
            let _ = view.update(cx, |view, cx| {
                let ranking = access(view);
                if ranking.take_ranks(&key, texts, result) {
                    ranking.rank(cx);
                    changed(view, cx);
                    cx.notify();
                }
            });
        });
        self.rank_task = Some(CancelableTask::new(cancel, task));
    }
}
