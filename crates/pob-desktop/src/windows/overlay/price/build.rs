//! What the item changes in the build that is open in pobrs.

use async_channel::Receiver;
use gpui::{AppContext, Context, InteractiveElement, IntoElement, ParentElement, Styled, px};
use pob_build::{CancelToken, ItemComparison};
use pob_session::{SessionChange, SessionKind};

use super::view::{heading, muted, section};
use super::{PricePopup, PricedItem};
use crate::session::CancelableTask;
use crate::widgets::item_card::{ItemDiffSection, diff_badges};
use crate::windows::crash;

/// Whether `change` can change the effect of an item on the open build.
fn concerns_a_window(change: &SessionChange) -> bool {
    let (SessionChange::Opened(id) | SessionChange::Closed(id) | SessionChange::Build { id, .. }) =
        change;
    id.kind() == SessionKind::Window
}

/// Waits for the next change of a build in a window. `false` when no more changes come.
async fn next_change(changes: &Receiver<SessionChange>) -> bool {
    while let Ok(change) = changes.recv().await {
        if concerns_a_window(&change) {
            // One comparison is enough for all changes until now.
            while changes.try_recv().is_ok() {}
            return true;
        }
    }
    false
}

impl PricePopup {
    /// Compares the item with the open build of its game, and again after each change of a build.
    pub(super) fn follow_build(&self, cx: &Context<Self>) -> CancelableTask {
        let cancel = CancelToken::new();
        let token = cancel.clone();
        let priced = self.item.clone();
        let changes = priced.sessions.changes();
        let task = cx.spawn(async move |popup, cx| {
            loop {
                let PricedItem {
                    sessions,
                    item,
                    check,
                    ..
                } = priced.clone();
                let cancel = token.clone();
                let effect = cx.background_spawn(async move {
                    crash::guard(|| sessions.compare_game_item(check.game, &item, &cancel))
                });
                let effect = effect.await;
                let shown = popup.update(cx, |popup, cx| {
                    let effect =
                        effect.unwrap_or_else(|report| crash::operation_failed(report, cx));
                    popup.build_effect = effect.ok().flatten();
                    cx.notify();
                });
                if shown.is_err() {
                    return;
                }
                if !next_change(&changes).await {
                    return;
                }
            }
        });
        CancelableTask::new(cancel, task)
    }

    /// The stat changes of the item in the build.
    pub(super) fn build_effect(&self, cx: &Context<Self>) -> Option<impl IntoElement + use<>> {
        let effect: &ItemComparison = self.build_effect.as_ref()?;
        let changes = ItemDiffSection::from_comparisons(std::slice::from_ref(effect));
        let changes = changes.into_iter().next()?;
        Some(
            section(cx)
                .debug_selector(|| format!("price-build: {}", changes.heading))
                .child(heading("In your build", None, cx))
                .child(muted(format!("{}:", changes.heading), cx).pb(px(8.)))
                .child(diff_badges(&changes.deltas)),
        )
    }
}
