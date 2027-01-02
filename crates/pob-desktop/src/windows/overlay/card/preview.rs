//! The preview window beside a price check card. It shows the listed item under the mouse, keeps
//! one window while the mouse moves between rows, and lets the mouse pass through it.

use gpui::{App, AppContext, Bounds, Context, Pixels, Size, WindowHandle, size};
use pob_trade::ListedItem;

use super::preview_view::{PREVIEW_MAX_WIDTH, PreviewView};
use super::{CARD_WIDTH, Overlay, popup_window_options};

/// The item shown in the preview window beside a price check.
#[derive(Clone, PartialEq)]
pub(in crate::windows::overlay) struct ListingPreview {
    pub(in crate::windows::overlay) item: ListedItem,
    /// Whether each mod of `item.mods` matches a filter that is on.
    pub(in crate::windows::overlay) searched: Vec<bool>,
    /// How many more listings the same seller has at this price.
    pub(in crate::windows::overlay) more: usize,
    /// The top edge of the hovered row in pixels from the top of the card.
    pub(in crate::windows::overlay) row_y: Pixels,
}

/// The open preview window of a card.
pub(super) struct PreviewWindow {
    /// The number of the preview window in this process.
    number: u64,
    /// The window, after it opened.
    window: Option<WindowHandle<PreviewView>>,
    /// The latest item that should show, while the window opens or updates.
    pending: ListingPreview,
    /// The top edge of the hovered row that the window shows.
    row_y: Pixels,
    /// The last bounds that the window moved to. `None` while the window is still hidden.
    bounds: Option<Bounds<f64>>,
}

impl PreviewWindow {
    /// The title of the window, by which the system finds it. The user does not see it.
    fn title(&self) -> String {
        format!("pobrs overlay preview {}", self.number)
    }

    /// Removes the window, if it already opened.
    pub(super) fn close(self, cx: &mut App) {
        if let Some(window) = self.window {
            let _ = window.update(cx, |_, window, _| window.remove_window());
        }
    }
}

impl Overlay {
    /// Shows `preview` beside the card `card_number`, reusing its preview window when one is open.
    pub(in crate::windows::overlay) fn show_preview(
        &mut self,
        card_number: u64,
        preview: ListingPreview,
        cx: &mut Context<Self>,
    ) {
        let Some(card) = self.open_card_mut(card_number) else {
            return;
        };
        if let Some(existing) = &mut card.preview {
            existing.row_y = preview.row_y;
            existing.pending = preview.clone();
            if let Some(window) = existing.window {
                let _ = window.update(cx, |view, _, cx| view.set_preview(preview, cx));
            }
            return;
        }
        let place = card.place;
        let card_size = card
            .size
            .unwrap_or_else(|| size(CARD_WIDTH, place.max_height()));
        let card_bounds = place.bounds(card_size, card.top);
        let initial_bounds = place.preview_bounds(
            card_bounds,
            card_size.width,
            CARD_WIDTH,
            preview.row_y,
            size(PREVIEW_MAX_WIDTH, place.max_height()),
        );
        self.previews_opened += 1;
        let preview_number = self.previews_opened;
        let state = PreviewWindow {
            number: preview_number,
            window: None,
            pending: preview.clone(),
            row_y: preview.row_y,
            bounds: None,
        };
        let title = state.title();
        if let Some(card) = self.open_card_mut(card_number) {
            card.preview = Some(state);
        }
        let options = popup_window_options(&place, initial_bounds);
        let initial = preview.clone();
        let overlay = cx.weak_entity();
        let max_height = place.max_height();
        let opening = cx.open_window(options, move |window, cx| {
            window.set_window_title(&title);
            cx.new(|_| PreviewView::new(card_number, preview_number, max_height, preview, overlay))
        });
        cx.spawn(async move |overlay, cx| {
            let Ok(window) = opening.await else {
                let _ = overlay.update(cx, |overlay, _| {
                    if overlay.has_preview(card_number, preview_number)
                        && let Some(card) = overlay.open_card_mut(card_number)
                    {
                        card.preview = None;
                    }
                });
                return;
            };
            let result = overlay.update(cx, |overlay, _| {
                let card = overlay.open_card_mut(card_number)?;
                let state = card
                    .preview
                    .as_mut()
                    .filter(|state| state.number == preview_number)?;
                state.window = Some(window);
                let updated = (state.pending != initial).then(|| state.pending.clone());
                Some(updated)
            });
            match result {
                Ok(Some(Some(updated))) => {
                    let _ = window.update(cx, |view, _, cx| view.set_preview(updated, cx));
                }
                Ok(Some(None)) => {}
                _ => {
                    // The preview or its card closed before the window opened.
                    let _ = window.update(cx, |_, window, _| window.remove_window());
                }
            }
        })
        .detach();
    }

    /// Closes the preview window of the card `card_number`.
    pub(super) fn close_preview(&mut self, card_number: u64, cx: &mut Context<Self>) {
        if let Some(preview) = self
            .open_card_mut(card_number)
            .and_then(|card| card.preview.take())
        {
            preview.close(cx);
        }
    }

    /// Shows the preview window of the card `card_number` above the card again. The system puts the
    /// card first when it gets a click or the keyboard, and the preview can cover a part of it.
    pub(super) fn raise_preview(&mut self, card_number: u64, cx: &Context<Self>) {
        let input = self.input.clone();
        let preview = self
            .open_card_mut(card_number)
            .and_then(|card| card.preview.as_ref())
            .filter(|preview| preview.bounds.is_some());
        let Some((number, title)) = preview.map(|preview| (preview.number, preview.title())) else {
            return;
        };
        cx.spawn(async move |overlay, cx| {
            let is_open = overlay.update(cx, |overlay, _| overlay.has_preview(card_number, number));
            if is_open.unwrap_or(false) {
                input.show_window(&title);
            }
        })
        .detach();
    }

    /// Whether the card `card_number` still owns the preview window `preview_number`.
    fn has_preview(&self, card_number: u64, preview_number: u64) -> bool {
        self.card
            .as_ref()
            .filter(|card| card.number == card_number)
            .and_then(|card| card.preview.as_ref())
            .is_some_and(|preview| preview.number == preview_number)
    }

    /// Fits the preview window `preview_number` of card `card_number` to `preview_size`, and then
    /// lets the mouse through and shows it.
    pub(super) fn fit_preview(
        &mut self,
        card_number: u64,
        preview_number: u64,
        preview_size: Size<Pixels>,
        cx: &Context<Self>,
    ) {
        let input = self.input.clone();
        let Some(card) = self.open_card_mut(card_number) else {
            return;
        };
        let place = card.place;
        let card_size = card
            .size
            .unwrap_or_else(|| size(CARD_WIDTH, place.max_height()));
        let card_bounds = place.bounds(card_size, card.top);
        let Some(preview) = card
            .preview
            .as_mut()
            .filter(|preview| preview.number == preview_number)
        else {
            return;
        };
        let bounds = place.preview_bounds(
            card_bounds,
            card_size.width,
            CARD_WIDTH,
            preview.row_y,
            preview_size,
        );
        if preview.bounds == Some(bounds) {
            return;
        }
        let is_hidden = preview.bounds.replace(bounds).is_none();
        let title = preview.title();
        cx.spawn(async move |overlay, cx| {
            let is_open = overlay.update(cx, |overlay, _| {
                overlay.has_preview(card_number, preview_number)
            });
            if !is_open.unwrap_or(false) {
                return;
            }
            input.move_window(&title, bounds);
            if is_hidden {
                input.pass_mouse(&title);
                input.show_window(&title);
            }
        })
        .detach();
    }
}
