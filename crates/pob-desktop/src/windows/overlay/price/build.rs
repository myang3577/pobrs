//! What the item changes in the build that is open in pobrs.

use async_channel::Receiver;
use gpui::{AppContext, Context, IntoElement, Role, div, prelude::*, px};
use pob_build::{CancelToken, ItemComparison};
use pob_session::{SessionChange, SessionKind};
use rubigo::{FocusableRow, Icon, IconName, Theme};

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
                    shown,
                    ..
                } = priced.clone();
                let cancel = token.clone();
                let effect = cx.background_spawn(async move {
                    crash::guard(|| sessions.compare_game_item(shown.check.game, &item, &cancel))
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

    /// The stat changes of the item in the build, below a row that shows or hides them.
    pub(super) fn build_effect(&self, cx: &Context<Self>) -> Option<impl IntoElement + use<>> {
        let effect: &ItemComparison = self.build_effect.as_ref()?;
        let changes = ItemDiffSection::from_comparisons(std::slice::from_ref(effect));
        let changes = changes.into_iter().next()?;
        let theme = Theme::get(cx);
        let shows = self.shows_build;
        let icon = if shows {
            IconName::ChevronDown
        } else {
            IconName::ChevronRight
        };
        let icon = Icon::new(icon).size(px(14.)).color(theme.colors.text_muted);
        let title = div()
            .id("price-build-title")
            .debug_selector(|| "price-build-title".to_owned())
            .role(Role::Button)
            .aria_label("In your build")
            .aria_expanded(shows)
            .focusable_row(theme)
            .flex()
            .items_center()
            .justify_between()
            .cursor_pointer()
            .on_click(cx.listener(|popup, _, _, cx| {
                popup.shows_build = !popup.shows_build;
                cx.notify();
            }))
            .child(heading("In your build", None, cx))
            .child(icon);
        let part = section()
            .mt(px(8.))
            .py(px(8.))
            .border_t(theme.border.width)
            .border_color(theme.colors.hairline)
            .child(title);
        Some(if shows {
            let text = format!("{}:", changes.heading);
            part.child(
                div()
                    .debug_selector(|| format!("price-build: {}", changes.heading))
                    .child(muted(text, cx).py(px(4.)))
                    .child(diff_badges(&changes.deltas)),
            )
        } else {
            part
        })
    }
}
