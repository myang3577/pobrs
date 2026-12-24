//! The card of the hovered or focused row, and its Alt lock.

use std::rc::Rc;

use gpui::{AnyElement, App, Bounds, Context, IntoElement, Pixels, Window};
use pob_build::trade::TradeSlot;
use pob_session::views::items::database::DatabaseKind;
use pob_session::views::items::database::upgrades::{UpgradeOrigin, UpgradeSource};

use super::filters::SlotFilter;
use super::{UpgradeBrowser, UpgradeEvent, UpgradeRow};
use crate::assets::item_art::item_art_asset;
use crate::widgets::input::focus_within::BoundsCell;
use crate::widgets::item_card::{ItemCardView, PreviewTarget, floating_card};
use crate::widgets::keywords::{LockStep, TooltipCard};

/// Frozen card of a row and the bounds of the row while Alt locks it in place.
#[derive(Clone)]
pub(super) struct LockedRowCard {
    anchor: Bounds<Pixels>,
    card: ItemCardView,
}

impl TooltipCard for LockedRowCard {
    fn id(&self) -> String {
        self.card.tooltip_id()
    }

    fn card(&self, _: &mut Window, _: &mut App) -> Option<AnyElement> {
        Some(self.card.clone().into_any_element())
    }
}

impl UpgradeBrowser {
    pub(super) fn sync_hover_lock(&mut self, window: &Window, cx: &mut Context<Self>) -> bool {
        match self.lock.step(window, cx) {
            LockStep::Capture => {
                let captured = self.hovered.as_ref().and_then(|(row, bounds)| {
                    Some(LockedRowCard {
                        anchor: bounds.get(),
                        card: self.build_card(*row, cx)?,
                    })
                });
                self.lock.capture(captured, cx)
            }
            LockStep::Locked => true,
            LockStep::Unlocked => {
                self.apply_live_hover(cx);
                false
            }
            LockStep::Idle => false,
        }
    }

    fn apply_live_hover(&mut self, cx: &mut Context<Self>) {
        // The card compares the item in the slot of the list, as the columns do.
        let slot = match (&self.filters.slot, &self.place) {
            (SlotFilter::Selected, Some(place)) => match &place.slot {
                TradeSlot::Slot(slot) => Some(slot.clone()),
                TradeSlot::Socket(_) => None,
            },
            _ => None,
        };
        let target = self.hovered.as_ref().and_then(|(row, _)| {
            let item = &self.item(*row)?.item;
            let mut target =
                PreviewTarget::text(&item.raw).with_base(&item.base_name, &item.base_lines);
            target.slot = slot;
            Some(target)
        });
        let raw = target.as_ref().map(|target| target.raw.clone());
        cx.emit(UpgradeEvent::Hover(raw));
        let session = self.session.clone();
        self.preview.set(
            target.as_ref(),
            &session,
            |this: &mut Self| &mut this.preview,
            cx,
        );
    }

    /// Clears the hover of a row that left the list, and shows the hovered row for a new build.
    pub(super) fn refresh_hover(&mut self, cx: &mut Context<Self>) {
        let Some((row, _)) = &self.hovered else {
            return;
        };
        let shown = self.item(*row).is_some_and(|item| {
            let raw = self.preview.target().map(|target| target.raw.as_str());
            self.rows.contains(row) && raw == Some(item.item.raw.as_str())
        });
        if !shown {
            self.hovered = None;
        }
        if !self.lock.is_locked() {
            self.apply_live_hover(cx);
        }
    }

    pub(super) fn hover_row(
        &mut self,
        row: UpgradeRow,
        bounds: &BoundsCell,
        hovered: bool,
        window: Option<&Window>,
        cx: &mut Context<Self>,
    ) {
        let locked = match window {
            Some(window) => self.sync_hover_lock(window, cx),
            None => self.lock.is_locked(),
        };
        if hovered {
            self.hovered = Some((row, Rc::clone(bounds)));
        } else if self
            .hovered
            .as_ref()
            .is_some_and(|(known, _)| *known == row)
        {
            self.hovered = None;
        } else {
            return;
        }
        if !locked {
            self.apply_live_hover(cx);
        }
        cx.notify();
    }

    fn build_card(&self, row: UpgradeRow, cx: &App) -> Option<ItemCardView> {
        let target = self.preview.target()?;
        let origin = self.item(row)?.origin;
        let computed = self.preview.card().cloned();
        let build_session = self.session.read(cx).build_session();
        let art = item_art_asset(
            build_session,
            self.game,
            target.art_source(computed.as_ref()),
        );
        let mut card = ItemCardView::new(target.raw.clone(), computed)
            .id("upgrade-hover-card")
            .manifest(super::super::detail::game_manifest(&self.session, cx))
            .item_art(art)
            .ranges(row.source == UpgradeSource::Database(DatabaseKind::Unique))
            .database(matches!(origin, UpgradeOrigin::Database(_)))
            .diffs(self.preview.diffs())
            .skills(self.preview.skills());
        if let Some((base_name, base_lines)) = &target.base {
            card = card.base(base_name.clone(), base_lines.clone());
        }
        Some(card)
    }

    /// The card of the hovered row, or the card that Alt locks in place.
    pub(super) fn render_card(
        &self,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        if let Some(locked) = self.lock.locked() {
            let card = self.lock.frame(locked.card.clone());
            return Some(floating_card(locked.anchor, card, window));
        }
        if self.lock.blocked_by_other(window, cx) {
            return None;
        }
        let (row, bounds) = self.hovered.as_ref()?;
        let card = self.build_card(*row, cx)?;
        Some(floating_card(bounds.get(), card, window))
    }
}
