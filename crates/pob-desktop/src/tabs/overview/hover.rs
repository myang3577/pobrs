//! The card of the hovered or focused item of the gear panel, with its stat changes. Holding Alt
//! locks it in place.

use std::rc::Rc;

use gpui::{AnyElement, App, Bounds, Context, Pixels, Window};

use super::{Facts, OverviewTab};
use crate::assets::item_art::card_manifests;
use crate::widgets::input::focus_within::{BoundsCell, FocusTargets};
use crate::widgets::item_card::{ItemCardView, ItemPreview, PreviewTarget, floating_card};
use crate::widgets::keywords::{LockStep, TooltipLock};

/// The hovered item and its card.
#[derive(Default)]
pub(super) struct GearHover {
    /// The slot of the item and the bounds of its tile.
    place: Option<(String, BoundsCell)>,
    preview: ItemPreview,
    lock: TooltipLock<ItemCardView>,
    /// The bounds of the tile of the locked card.
    locked_at: Bounds<Pixels>,
    /// The tiles, by slot. A focused tile shows its item like a hovered tile.
    pub(super) tiles: FocusTargets<String>,
}

impl OverviewTab {
    pub(super) fn sync_tiles(
        &mut self,
        facts: &Facts,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let slots = facts.gear.iter().map(|item| item.slot.clone());
        self.hover
            .tiles
            .sync(slots, window, cx, |tab, slot, focused, bounds, cx| {
                tab.set_hover(slot, focused, Rc::clone(bounds), None, cx);
            });
    }

    /// Shows the item of `slot`, or hides it when the pointer or the focus leaves it.
    pub(super) fn set_hover(
        &mut self,
        slot: &str,
        hovered: bool,
        bounds: BoundsCell,
        window: Option<&Window>,
        cx: &mut Context<Self>,
    ) {
        if let Some(window) = window {
            self.sync_lock(window, cx);
        }
        if hovered {
            self.hover.place = Some((slot.to_owned(), bounds));
        } else if self.hover.place.as_ref().is_some_and(|(of, _)| of == slot) {
            self.hover.place = None;
        } else {
            return;
        }
        self.refresh_hover(cx);
        cx.notify();
    }

    /// Reads the hovered item again from the current build. A locked card stays as it is.
    pub(super) fn refresh_hover(&mut self, cx: &mut Context<Self>) {
        if self.hover.lock.is_locked() {
            return;
        }
        let target = self.hover.place.as_ref().and_then(|(slot, _)| {
            let build = self.session.read(cx).build()?;
            let id = build.items.iter().find(|item| item.slot == *slot)?.id;
            let item = build.all_items.iter().find(|item| item.id == id)?;
            let card = build.item_cards.get(&id).cloned();
            Some(
                PreviewTarget::build_item(item, card, true)
                    .with_base(&item.craft_state.base_name, &item.craft_state.base_lines),
            )
        });
        let session = self.session.clone();
        self.hover.preview.set(
            target.as_ref(),
            &session,
            |tab: &mut Self| &mut tab.hover.preview,
            cx,
        );
    }

    fn sync_lock(&mut self, window: &Window, cx: &mut Context<Self>) {
        match self.hover.lock.step(window, cx) {
            LockStep::Capture => {
                let place = self.hover.place.as_ref();
                self.hover.locked_at = place.map_or_default(|(_, bounds)| bounds.get());
                let card = self.hover.place.as_ref().and_then(|_| self.card(cx));
                self.hover.lock.capture(card, cx);
            }
            LockStep::Unlocked => self.refresh_hover(cx),
            LockStep::Locked | LockStep::Idle => {}
        }
    }

    fn card(&self, cx: &App) -> Option<ItemCardView> {
        let preview = &self.hover.preview;
        let target = preview.target()?;
        let computed = preview.card().cloned();
        let session = self.session.read(cx);
        let (manifest, art) = card_manifests(
            session.build_session(),
            session.active_game(),
            target.art_source(computed.as_ref()),
        );
        let mut card = ItemCardView::new(target.raw.clone(), computed)
            .id("overview-item-card")
            .manifest(manifest)
            .item_art(art)
            .diffs(preview.diffs())
            .skills(preview.skills());
        if let Some((name, lines)) = &target.base {
            card = card.base(name.clone(), lines.clone());
        }
        Some(card)
    }

    /// The card of the hovered item beside its tile, or the locked card.
    pub(super) fn render_hover_card(
        &mut self,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        self.sync_lock(window, cx);
        if let Some(locked) = self.hover.lock.locked() {
            let card = self.hover.lock.frame(locked.clone());
            return Some(floating_card(self.hover.locked_at, card, window));
        }
        if self.hover.lock.blocked_by_other(window, cx) {
            return None;
        }
        let (_, bounds) = self.hover.place.as_ref()?;
        Some(floating_card(bounds.get(), self.card(cx)?, window))
    }
}
