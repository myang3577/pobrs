//! The window of a card.

use gpui::{
    App, AppContext, Context, Entity, FocusHandle, IntoElement, KeyDownEvent, ParentElement,
    Pixels, Render, Styled, WeakEntity, Window, div, prelude::*,
};
use rubigo::Theme;

use super::{CARD_WIDTH, CardContent, messages};
use crate::widgets::input::lost_focus::restore_lost_focus;
use crate::windows::overlay::live::LiveNotice;
use crate::windows::overlay::price::{PriceClosed, PricePopup};
use crate::windows::overlay::{Overlay, on_system_close};

/// What the window shows.
enum Body {
    Notice(&'static str),
    Live(LiveNotice),
    Price(Entity<PricePopup>),
    Permission,
}

/// The view of a card. It has the size of the card in the window, and nothing around it.
pub(super) struct CardView {
    number: u64,
    /// The window is not higher than its card, so the card cannot take its limit from the window.
    max_height: Pixels,
    body: Body,
    overlay: WeakEntity<Overlay>,
    focus: FocusHandle,
}

impl CardView {
    pub(super) fn new(
        number: u64,
        max_height: Pixels,
        content: CardContent,
        overlay: WeakEntity<Overlay>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let focus = cx.focus_handle();
        window.focus(&focus, cx);
        cx.observe_window_activation(window, |view, window, cx| {
            let active = window.is_window_active();
            view.tell(cx, move |overlay, number, _| {
                if let Some(card) = overlay.open_card_mut(number) {
                    card.has_keyboard = active;
                }
            });
        })
        .detach();
        on_system_close(window, |view, cx| view.close(cx), cx);
        // The search button goes away after a click, and `Esc` needs a focus.
        cx.on_focus_lost(window, |view, window, cx| {
            restore_lost_focus(|_| view.focus.clone(), window, cx);
        })
        .detach();
        let body = match content {
            CardContent::Notice(text) => Body::Notice(text),
            CardContent::Live(notice) => Body::Live(notice),
            CardContent::Permission => Body::Permission,
            CardContent::Price { item, .. } => {
                let popup = cx.new(|cx| PricePopup::new(*item, window, cx));
                cx.subscribe(&popup, |view, _, _: &PriceClosed, cx| view.close(cx))
                    .detach();
                Body::Price(popup)
            }
        };
        Self {
            number,
            max_height,
            body,
            overlay,
            focus,
        }
    }

    /// Calls `act` on the overlay after the current event, because the overlay can close the window
    /// that handles the event.
    pub(super) fn tell(
        &self,
        cx: &mut App,
        act: impl FnOnce(&mut Overlay, u64, &mut Context<Overlay>) + 'static,
    ) {
        let overlay = self.overlay.clone();
        let number = self.number;
        cx.defer(move |cx| {
            let _ = overlay.update(cx, |overlay, cx| act(overlay, number, cx));
        });
    }

    pub(super) fn close(&self, cx: &mut App) {
        self.tell(cx, |overlay, _, cx| overlay.close_card(cx));
    }
}

impl Render for CardView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let content = match &self.body {
            Body::Notice(text) => messages::notice(text, cx),
            Body::Live(notice) => messages::live(notice, cx),
            Body::Permission => messages::permission(cx),
            Body::Price(popup) => popup.clone().into_any_element(),
        };
        let is_price = matches!(self.body, Body::Price(_));
        let theme = Theme::get(cx);
        let view = cx.weak_entity();
        let card = div()
            .id("overlay-card")
            .bg(theme.colors.surface)
            .border(theme.border.width)
            .border_color(theme.colors.border_strong)
            .map(|card| {
                if is_price {
                    card.flex_none().w(CARD_WIDTH).h(self.max_height)
                } else {
                    card.max_w(CARD_WIDTH)
                        .max_h(self.max_height)
                        .overflow_y_scroll()
                        .rounded(theme.border.panel_radius)
                }
            })
            .on_mouse_move(cx.listener(|view, _, window, cx| {
                if !window.is_window_active() {
                    view.tell(cx, |overlay, number, cx| overlay.enter_card(number, cx));
                }
            }))
            .capture_any_mouse_down(cx.listener(|view, _, _, cx| {
                view.tell(cx, |overlay, number, _| overlay.click_card(number));
            }))
            .child(content);
        div()
            .size_full()
            .flex()
            .items_start()
            .track_focus(&self.focus)
            .on_key_down(cx.listener(|view, event: &KeyDownEvent, _, cx| {
                if event.keystroke.key == "escape" {
                    view.close(cx);
                }
            }))
            .on_children_prepainted(move |children, _, cx| {
                if let Some(card) = children.first() {
                    let size = card.size;
                    let _ = view.update(cx, |view, cx| {
                        view.tell(cx, move |overlay, number, cx| {
                            overlay.fit_card(number, size, cx);
                        });
                    });
                }
            })
            .font_family(theme.text.family.clone())
            .font_features(theme.text.features.clone())
            .text_size(theme.text.size)
            .text_color(theme.colors.text)
            .child(card)
    }
}
