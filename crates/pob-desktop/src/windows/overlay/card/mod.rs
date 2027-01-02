//! The card of the overlay: a small window over the game, near the cursor. The game keeps the
//! keyboard until the user moves the mouse into the card or clicks it.

mod cursor;
mod messages;
mod place;
mod preview;
mod preview_view;
mod view;

use std::time::Duration;

use gpui::{
    AppContext, Bounds, Context, Pixels, Point, Size, WindowBackgroundAppearance, WindowBounds,
    WindowHandle, WindowKind, WindowOptions, point, px, size,
};
use pob_session::settings::overlay::{OverlayAction, OverlayKey};
use rubigo::zoom;

use super::Overlay;
use super::live::LiveNotice;
use super::price::{PricedItem, RELATED_WIDTH};
#[cfg(test)]
pub(super) use cursor::CURSOR_INTERVAL;
use place::{CardPlace, CardSpot};
pub(super) use preview::ListingPreview;
use preview::PreviewWindow;
#[cfg(test)]
pub(super) use preview_view::PreviewView;
use view::CardView;
#[cfg(test)]
pub(super) use view::CardView as TestCardView;

/// The largest width of a card without related items.
const CARD_WIDTH: Pixels = px(400.);

/// The time that a notice stays.
pub(super) const NOTICE_TIME: Duration = Duration::from_secs(3);

/// The time that the live notice stays when it names refused keys. It has more text to read.
pub(super) const REFUSED_NOTICE_TIME: Duration = Duration::from_secs(8);

/// What a card shows.
pub(super) enum CardContent {
    /// A short text. It goes away, and it takes no key of the game.
    Notice(&'static str),
    /// The overlay is on in a game that just started. It goes away as a notice does.
    Live(LiveNotice),
    /// The price of an item.
    Price {
        item: Box<PricedItem>,
        /// The cursor when the user pressed the key on the item.
        at: Point<f64>,
        /// Whether the card stays when the cursor leaves the item.
        stays: bool,
    },
    /// The system does not let the app send keys.
    Permission,
}

impl CardContent {
    const fn kind(&self) -> CardKind {
        match self {
            Self::Notice(_) | Self::Live(_) => CardKind::Notice,
            Self::Price { stays: false, .. } => CardKind::Price,
            Self::Price { stays: true, .. } | Self::Permission => CardKind::Dialog,
        }
    }

    /// The largest width of the card.
    const fn width(&self) -> Pixels {
        match self {
            Self::Price { item, .. } => card_width(item.has_related()),
            _ => CARD_WIDTH,
        }
    }

    /// The time that the card stays when it is a notice.
    const fn notice_time(&self) -> Duration {
        match self {
            Self::Live(live) if !live.refused.is_empty() => REFUSED_NOTICE_TIME,
            _ => NOTICE_TIME,
        }
    }
}

/// The width of a price check, with its related items beside it.
const fn card_width(has_related: bool) -> Pixels {
    if has_related {
        px(400. + RELATED_WIDTH)
    } else {
        CARD_WIDTH
    }
}

/// How a card behaves.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum CardKind {
    /// It goes away, and it takes no key and no keyboard of the game.
    Notice,
    /// The user can use it.
    Dialog,
    /// The user can use it, and it closes when the cursor leaves the item or the card.
    Price,
}

/// How the user used a card.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum CardUse {
    /// The mouse was not in the card.
    Unused,
    /// The mouse moved into the card.
    Entered,
    /// The user clicked the card.
    Clicked,
}

/// The open card.
pub(super) struct Card {
    /// The number of the card in this process.
    number: u64,
    kind: CardKind,
    /// The process of the game that the live notice is for.
    live_in: Option<u32>,
    place: CardPlace,
    /// The top edge from the first size of the card, so that a new size does not move the card.
    top: Option<f64>,
    /// The size of the card in its window, from the first time that the window showed it.
    size: Option<Size<Pixels>>,
    /// The window, after it opened.
    window: Option<WindowHandle<CardView>>,
    /// The listing preview window beside the price check, while a row is hovered.
    preview: Option<PreviewWindow>,
    /// Whether the card has the keyboard, or takes it now.
    pub(super) has_keyboard: bool,
    used: CardUse,
    /// Whether neither the game nor the card had the keyboard at the last look.
    left: bool,
}

impl Card {
    /// The title of the window, by which the system finds it. The user does not see it.
    fn title(&self) -> String {
        format!("pobrs overlay {}", self.number)
    }

    /// Whether `at` is outside the card. It is `false` until the card has a size.
    fn is_outside(&self, at: Point<f64>) -> bool {
        self.size
            .is_some_and(|size| !self.place.bounds(size, self.top).contains(&at))
    }

    /// The place of the window of the game on the screen.
    pub(super) const fn game_window(&self) -> Bounds<f64> {
        self.place.game
    }

    /// Whether `Esc` closes the card while the game has the keyboard.
    pub(super) const fn takes_escape(&self) -> bool {
        !matches!(self.kind, CardKind::Notice)
    }
}

/// Window options shared by the overlay card and its listing preview window.
fn popup_window_options(place: &CardPlace, bounds: Bounds<f64>) -> WindowOptions {
    WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(place.screen.window_bounds(bounds))),
        titlebar: None,
        focus: false,
        show: false,
        kind: WindowKind::PopUp,
        is_movable: false,
        is_resizable: false,
        is_minimizable: false,
        display_id: Some(place.screen.display),
        window_background: WindowBackgroundAppearance::Transparent,
        ..WindowOptions::default()
    }
}

impl Overlay {
    /// Shows `content` in a card over the game. It replaces the open card.
    pub(super) fn open_card(&mut self, content: CardContent, cx: &mut Context<Self>) {
        self.close_card(cx);
        let kind = content.kind();
        let cursor = self.input.cursor();
        let (spot, cursor, live_in) = match &content {
            CardContent::Live(live) => (CardSpot::Bottom, cursor, Some(live.process)),
            CardContent::Price { at, .. } => (CardSpot::Panel, Some(*at), None),
            CardContent::Notice(_) | CardContent::Permission => (CardSpot::Cursor, cursor, None),
        };
        let notice_time = content.notice_time();
        let place = cursor.and_then(|cursor| self.card_place(spot, cursor, cx));
        let Some(place) = place else {
            return;
        };
        if kind == CardKind::Price && self.left_item(&place) {
            return;
        }
        self.cards_opened += 1;
        let number = self.cards_opened;
        let card = Card {
            number,
            kind,
            live_in,
            place,
            top: None,
            size: None,
            window: None,
            preview: None,
            has_keyboard: false,
            used: CardUse::Unused,
            left: false,
        };
        // The window has the largest size until the card has its size, and it is hidden until then.
        let largest = place.bounds(size(content.width(), place.max_height()), None);
        let options = popup_window_options(&place, largest);
        let title = card.title();
        let overlay = cx.weak_entity();
        self.card = Some(card);
        self.input.watch_clicks(kind != CardKind::Notice);
        self.follow_keys();
        if kind == CardKind::Price {
            Self::watch_cursor(number, cx);
        }
        let opening = cx.open_window(options, move |window, cx| {
            window.set_window_title(&title);
            cx.new(|cx| CardView::new(number, place, content, overlay, window, cx))
        });
        cx.spawn(async move |overlay, cx| {
            let Ok(window) = opening.await else {
                let _ = overlay.update(cx, |overlay, cx| {
                    if overlay.open_card_mut(number).is_some() {
                        overlay.remove_card(cx);
                    }
                });
                return;
            };
            let kept = overlay.update(cx, |overlay, _| {
                let card = overlay.open_card_mut(number);
                card.map(|card| card.window = Some(window)).is_some()
            });
            if !kept.unwrap_or(false) {
                // The card closed before its window opened.
                let _ = window.update(cx, |_, window, _| window.remove_window());
            } else if kind == CardKind::Notice {
                cx.background_executor().timer(notice_time).await;
                let _ = overlay.update(cx, |overlay, cx| overlay.close_notice(number, cx));
            }
        })
        .detach();
    }

    /// The place of a card for the cursor at `cursor`. `None` when the game lost the keyboard, for
    /// example during the read of an item.
    fn card_place(
        &self,
        spot: CardSpot,
        cursor: Point<f64>,
        cx: &Context<Self>,
    ) -> Option<CardPlace> {
        self.focused_game()?;
        let game = self.input.game_window()?;
        // The cursor can be on another display than the game while the game starts.
        let shown_at = match spot {
            CardSpot::Bottom => point(
                game.origin.x + game.size.width / 2.0,
                game.origin.y + game.size.height / 2.0,
            ),
            CardSpot::Cursor | CardSpot::Panel => cursor,
        };
        Some(CardPlace {
            game,
            cursor,
            screen: self.input.screen_at(shown_at, cx)?,
            zoom: zoom::factor(cx).into(),
            spot,
        })
    }

    /// The open card, if it is the card `number`.
    fn open_card_mut(&mut self, number: u64) -> Option<&mut Card> {
        self.card.as_mut().filter(|card| card.number == number)
    }

    /// The price check in the card, with the filters as the user set them. It stays open when it
    /// shows again. `None` for another card. Do not call this during an update of the window of the
    /// card.
    pub(super) fn shown_price(&self, cx: &mut Context<Self>) -> Option<CardContent> {
        let card = self.card.as_ref()?;
        let item = card.window?.update(cx, |view, _, cx| view.priced_item(cx));
        Some(CardContent::Price {
            item: Box::new(item.ok()??),
            at: card.place.cursor,
            stays: true,
        })
    }

    /// Does the work of `key`, which the card of the price check got: the system gives the keys of
    /// the overlay back while the game does not have the keyboard.
    fn press_in_price(&mut self, key: OverlayKey, cx: &mut Context<Self>) {
        let settings = self.sessions.overlay();
        let opens_app = key == settings.key(OverlayAction::OpenApp);
        if !opens_app && key != settings.key(OverlayAction::OpenDatabase) {
            return;
        }
        let Some(CardContent::Price { item, .. }) = self.shown_price(cx) else {
            return;
        };
        if opens_app {
            self.open_app(item.game(), None, cx);
        } else {
            self.open_entry(item.game(), item.entry().cloned(), cx);
        }
    }

    /// Closes the card. The game gets the keyboard back when the card had it. Do not call this
    /// during an update of the window of the card.
    pub(super) fn close_card(&mut self, cx: &mut Context<Self>) {
        let Some(card) = self.remove_card(cx) else {
            return;
        };
        if card.has_keyboard {
            self.input.focus_game();
        }
    }

    /// Closes the notice `number`, if no other card replaced it.
    fn close_notice(&mut self, number: u64, cx: &mut Context<Self>) {
        if self.open_card_mut(number).is_some() {
            self.close_card(cx);
        }
    }

    pub(super) fn remove_card(&mut self, cx: &mut Context<Self>) -> Option<Card> {
        let mut card = self.card.take()?;
        self.input.watch_clicks(false);
        self.follow_keys();
        if let Some(preview) = card.preview.take() {
            preview.close(cx);
        }
        if let Some(window) = card.window {
            let _ = window.update(cx, |_, window, _| window.remove_window());
        }
        Some(card)
    }

    /// Closes the card for a click outside it. The window that the user clicked gets the keyboard
    /// from the system.
    pub(super) fn click(&mut self, at: Point<f64>, cx: &mut Context<Self>) {
        let outside = self.card.as_ref().is_some_and(|card| card.is_outside(at));
        if outside {
            self.remove_card(cx);
        }
    }

    /// Closes the card when another app has the keyboard at two looks. The keyboard can be between
    /// the game and the card at one look.
    pub(super) fn follow_card(&mut self, game_has_keyboard: bool, cx: &mut Context<Self>) {
        let Some(card) = &mut self.card else {
            return;
        };
        let left = !game_has_keyboard && !card.has_keyboard;
        if left && card.left {
            // The user did not see all of the live notice, so the game shows it again.
            if let Some(process) = card.live_in {
                self.announced.remove(&process);
            }
            self.remove_card(cx);
        } else {
            card.left = left;
        }
    }

    /// Fits the window of the card `number` to the size of the card in it, and then shows it.
    fn fit_card(&mut self, number: u64, size: Size<Pixels>, cx: &Context<Self>) {
        let input = self.input.clone();
        let Some(card) = self.open_card_mut(number) else {
            return;
        };
        if card.size == Some(size) {
            return;
        }
        let is_hidden = card.size.replace(size).is_none();
        let is_notice = card.kind == CardKind::Notice;
        let title = card.title();
        let bounds = card.place.bounds(size, card.top);
        card.top.get_or_insert(bounds.origin.y);
        // The window reports its new size to the app at once, so the app cannot be busy.
        cx.spawn(async move |_, _| {
            input.move_window(&title, bounds);
            if is_hidden {
                if is_notice {
                    input.pass_mouse(&title);
                }
                input.show_window(&title);
            }
        })
        .detach();
    }

    /// Gives the keyboard to the card `number` after the mouse moved into it. A card that opened
    /// under the cursor waits until the mouse moves. The price of an item needs the modifier that
    /// keeps it open.
    fn enter_card(&mut self, number: u64, cx: &Context<Self>) {
        let input = self.input.clone();
        let cursor = input.cursor();
        let keeps_price = self.keeps_price();
        let Some(card) = self.open_card_mut(number) else {
            return;
        };
        let may_enter = match card.kind {
            CardKind::Notice => false,
            CardKind::Dialog => true,
            CardKind::Price => keeps_price,
        };
        let waits = !may_enter || card.used != CardUse::Unused || cursor == Some(card.place.cursor);
        if let Some(window) = card.window.filter(|_| !waits) {
            card.used = CardUse::Entered;
            // The window tells this only later, and the card can close before.
            card.has_keyboard = true;
            let title = card.title();
            cx.spawn(async move |overlay, cx| {
                let is_open =
                    overlay.update(cx, |overlay, _| overlay.open_card_mut(number).is_some());
                if is_open.unwrap_or(false) {
                    input.focus_window(&title, window.into(), cx);
                    let _ = overlay.update(cx, |overlay, cx| overlay.raise_preview(number, cx));
                }
            })
            .detach();
        }
    }

    /// Makes the system ask the user to let the app send keys, and opens the page for it.
    pub(super) fn ask_for_permission(&mut self, cx: &mut Context<Self>) {
        self.remove_card(cx);
        self.hide_app(cx);
        self.input.ask_to_send_keys();
        cx.open_url(messages::PERMISSION_PAGE);
    }
}
