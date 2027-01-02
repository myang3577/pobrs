//! Hover tracking of listing rows for the preview window beside a price check.

use std::cell::RefCell;
use std::rc::Rc;

use gpui::{Context, Pixels};

use super::{ListingPreviewChanged, Listings, PricePopup, listings};

/// Hover state of the listing rows, which feeds the preview window beside the card.
#[derive(Default)]
pub(super) struct ListingHover {
    /// The offer row under the mouse.
    pub(super) hovered: Option<usize>,
    /// The offer row last sent to the preview window.
    shown: Option<usize>,
    /// Whether a deferred update to the preview window is already queued for this event.
    sync_queued: bool,
    /// Changes with each set of listings so GPUI resets row hover state between searches.
    pub(super) generation: usize,
    /// The top edge of each painted listing row, in pixels from the top of the card.
    pub(super) row_tops: Rc<RefCell<Vec<Pixels>>>,
}

impl PricePopup {
    /// Updates which listing row is hovered, and queues one preview update for the end of the
    /// event so passing over rows does no extra work.
    pub(super) fn hover_listing(&mut self, index: usize, hovered: bool, cx: &mut Context<Self>) {
        let next = if hovered {
            Some(index)
        } else if self.listing_hover.hovered == Some(index) {
            None
        } else {
            return;
        };
        if next == self.listing_hover.hovered {
            return;
        }
        self.listing_hover.hovered = next;
        cx.notify();
        if self.listing_hover.sync_queued {
            return;
        }
        self.listing_hover.sync_queued = true;
        let popup = cx.weak_entity();
        cx.defer(move |cx| {
            let _ = popup.update(cx, |popup, cx| {
                popup.listing_hover.sync_queued = false;
                popup.emit_preview(cx);
            });
        });
    }

    /// Sends the current hovered listing to the card when the row changed.
    fn emit_preview(&mut self, cx: &mut Context<Self>) {
        if self.listing_hover.hovered == self.listing_hover.shown {
            return;
        }
        self.listing_hover.shown = self.listing_hover.hovered;
        let preview = self.listing_hover.hovered.and_then(|index| {
            let Some(Listings::Found(found)) = &self.listings else {
                return None;
            };
            let row_y = self
                .listing_hover
                .row_tops
                .borrow()
                .get(index)
                .copied()
                .unwrap_or_default();
            listings::preview_of(found, index, row_y, |stat| {
                self.item.shown.check.searches_for(stat)
            })
        });
        cx.emit(ListingPreviewChanged(preview));
    }

    /// Closes the listing preview when the listings change or the user switches tabs.
    pub(super) fn clear_preview(&mut self, cx: &mut Context<Self>) {
        self.listing_hover.generation = self.listing_hover.generation.wrapping_add(1);
        let had_hovered = self.listing_hover.hovered.take().is_some();
        let had_shown = self.listing_hover.shown.take().is_some();
        if had_hovered || had_shown {
            cx.emit(ListingPreviewChanged(None));
        }
    }

    /// Replaces the shown listings in tests with hand-made items.
    #[cfg(test)]
    pub(in crate::windows::overlay) fn set_listings(
        &mut self,
        listings: Vec<pob_trade::TradeListing>,
        cx: &mut Context<Self>,
    ) {
        self.task = None;
        self.clear_preview(cx);
        self.listings = Some(Listings::Found(super::search::Found {
            total: listings.len() as u64,
            listings: listings.into(),
            has_filters: true,
        }));
        cx.notify();
    }
}
