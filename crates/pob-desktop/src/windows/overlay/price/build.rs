//! What the item changes in the build that is open in pobrs.

use async_channel::Receiver;
use gpui::{AppContext, Context, InteractiveElement, IntoElement, ParentElement, Styled, Task, px};
use pob_build::ItemComparison;
use pob_session::{SessionChange, Sessions};

use super::view::{heading, muted, section};
use super::{PricePopup, PricedItem};
use crate::widgets::item_card::{ItemDiffSection, diff_badges};

/// Whether `change` can change the effect of an item on the build of the last used window.
fn concerns_the_build(sessions: &Sessions, change: &SessionChange) -> bool {
    match change {
        SessionChange::Opened(_) => false,
        SessionChange::Closed(_) => true,
        SessionChange::Build { id, .. } => sessions.focused_window() == Some(*id),
    }
}

/// Waits for the next change of the build. `false` when no more changes come.
async fn next_change(sessions: &Sessions, changes: &Receiver<SessionChange>) -> bool {
    while let Ok(change) = changes.recv().await {
        if concerns_the_build(sessions, &change) {
            // One comparison is enough for all changes until now.
            while changes.try_recv().is_ok() {}
            return true;
        }
    }
    false
}

impl PricePopup {
    /// Compares the item with the build of the last used window, and again after each change of
    /// that build.
    pub(super) fn follow_build(&self, cx: &Context<Self>) -> Task<()> {
        let priced = self.item.clone();
        let changes = priced.sessions.changes();
        cx.spawn(async move |popup, cx| {
            loop {
                let PricedItem {
                    sessions,
                    item,
                    check,
                    ..
                } = priced.clone();
                let effect = cx.background_spawn(async move {
                    let session = sessions.get(&sessions.focused_window()?)?;
                    session.compare_game_item(check.game, &item).ok().flatten()
                });
                let effect = effect.await;
                let shown = popup.update(cx, |popup, cx| {
                    popup.build_effect = effect;
                    cx.notify();
                });
                if shown.is_err() {
                    return;
                }
                if !next_change(&priced.sessions, &changes).await {
                    return;
                }
            }
        })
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
