//! The in-game card of the item, which shows while the pointer is on its art.

use gpui::{App, Context, Entity, IntoElement, Render, Window};

use crate::assets::item_art::card_manifests;
use crate::tabs::craft::state::CraftState;
use crate::widgets::item_card::{ItemCardView, PreviewTarget};

/// A tooltip with an item card.
pub(super) struct CardTooltip(ItemCardView);

impl CardTooltip {
    /// The card of the item of `state`. `None` when the item has a modifier that is not revealed,
    /// because the item text cannot hold it.
    pub(super) fn of(state: &Entity<CraftState>, cx: &App) -> Option<Self> {
        let state = state.read(cx);
        let raw = state.bench()?.item_text().ok()?;
        let target = PreviewTarget::text(&raw);
        let session = state.session().read(cx).build_session();
        let (manifest, art) = card_manifests(session, state.game(), target.art_source(None));
        Some(Self(
            ItemCardView::new(raw, None)
                .id("craft-item-card")
                .manifest(manifest)
                .item_art(art),
        ))
    }
}

impl Render for CardTooltip {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        self.0.clone().into_any_element()
    }
}
