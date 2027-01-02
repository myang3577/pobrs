//! The window of a card.

use gpui::{
    AnyElement, App, AppContext, Context, Entity, FocusHandle, InputEvent, IntoElement,
    KeyDownEvent, MouseButton, MouseDownEvent, MouseUpEvent, ParentElement, Render, Styled,
    WeakEntity, Window, div, prelude::*, px,
};
use rubigo::Theme;

use super::place::CardPlace;
use super::{CARD_WIDTH, CardContent, card_width, messages};
use crate::widgets::input::lost_focus::restore_lost_focus;
use crate::windows::overlay::input::HeldModifier;
use crate::windows::overlay::live::LiveNotice;
use crate::windows::overlay::page::overlay_key;
use crate::windows::overlay::price::{
    ListingPreviewChanged, OpenEntry, PriceClosed, PricePopup, PricedItem, RELATED_WIDTH,
};
use crate::windows::overlay::{Overlay, on_system_close};

/// What the window shows.
enum Body {
    Notice(&'static str),
    Live(LiveNotice),
    Price(Entity<PricePopup>),
    Permission,
}

/// The view of a card. It has the size of the card in the window, and nothing around it.
pub(in crate::windows::overlay) struct CardView {
    number: u64,
    /// The window is not higher than its card, so the card cannot take its limit from the window.
    place: CardPlace,
    body: Body,
    overlay: WeakEntity<Overlay>,
    focus: FocusHandle,
    /// Whether the last press of a mouse button was a click with `Ctrl` on macOS.
    ctrl_click: bool,
    _preview_subscription: Option<gpui::Subscription>,
}

impl CardView {
    pub(super) fn new(
        number: u64,
        place: CardPlace,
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
        let mut preview_subscription = None;
        let body = match content {
            CardContent::Notice(text) => Body::Notice(text),
            CardContent::Live(notice) => Body::Live(notice),
            CardContent::Permission => Body::Permission,
            CardContent::Price { item, .. } => {
                let popup = cx.new(|cx| PricePopup::new(*item, window, cx));
                cx.subscribe(&popup, |view, _, _: &PriceClosed, cx| view.close(cx))
                    .detach();
                cx.subscribe(&popup, |view, _, OpenEntry(game, entry), cx| {
                    let (game, entry) = (*game, entry.clone());
                    view.tell(cx, move |overlay, _, cx| {
                        overlay.open_app(game, Some(entry), cx);
                    });
                })
                .detach();
                // Paint-time hover changes run inside `window.defer`, which borrows `CardView`.
                // `App::subscribe` delivers the event without borrowing `CardView`.
                let preview_overlay = overlay.clone();
                preview_subscription = Some(App::subscribe(
                    cx,
                    &popup,
                    move |_, ListingPreviewChanged(preview), cx| {
                        let preview = preview.clone();
                        let overlay = preview_overlay.clone();
                        cx.defer(move |cx| {
                            let _ = overlay.update(cx, |overlay, cx| match preview {
                                Some(preview) => overlay.show_preview(number, preview, cx),
                                None => overlay.close_preview(number, cx),
                            });
                        });
                    },
                ));
                Body::Price(popup)
            }
        };
        Self {
            number,
            place,
            body,
            overlay,
            focus,
            ctrl_click: false,
            _preview_subscription: preview_subscription,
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

    /// Keeps the card open after a click. On macOS, GPUI makes a right click of a click with
    /// `Ctrl`. Here the user still holds `Ctrl` from the way into the card, so it is a left click
    /// again.
    fn press_mouse(&mut self, event: &MouseDownEvent, window: &Window, cx: &mut Context<Self>) {
        self.tell(cx, |overlay, number, cx| overlay.click_card(number, cx));
        let holds_ctrl = self
            .overlay
            .read_with(cx, |overlay, _| overlay.input.is_held(HeldModifier::Ctrl));
        self.ctrl_click = cfg!(target_os = "macos")
            && event.button == MouseButton::Right
            && holds_ctrl.unwrap_or(false);
        if self.ctrl_click {
            let button = MouseButton::Left;
            replace_event(MouseDownEvent { button, ..*event }, window, cx);
        }
    }

    fn release_mouse(&mut self, event: &MouseUpEvent, window: &Window, cx: &mut Context<Self>) {
        // The button is the left one when the user released `Ctrl` first.
        if std::mem::take(&mut self.ctrl_click) && event.button == MouseButton::Right {
            let button = MouseButton::Left;
            replace_event(MouseUpEvent { button, ..*event }, window, cx);
        }
    }

    /// The price check, with its related items on the side that is away from the checked item.
    fn price(&self, popup: &Entity<PricePopup>, cx: &App) -> AnyElement {
        let Some(related) = popup.read(cx).related().cloned() else {
            return popup.clone().into_any_element();
        };
        let theme = Theme::get(cx);
        let is_on_left = self.place.is_on_left(card_width(true));
        let related = div()
            .flex_none()
            .w(px(RELATED_WIDTH))
            .h_full()
            .border_color(theme.colors.border_strong)
            .map(|side| {
                if is_on_left {
                    side.border_r(theme.border.width)
                } else {
                    side.border_l(theme.border.width)
                }
            })
            .child(related);
        let popup = div().flex_1().min_w_0().h_full().child(popup.clone());
        div()
            .flex()
            .size_full()
            .map(|card| {
                if is_on_left {
                    card.child(related).child(popup)
                } else {
                    card.child(popup).child(related)
                }
            })
            .into_any_element()
    }

    /// The item of the price check, with the filters as the user set them.
    pub(super) fn priced_item(&self, cx: &mut App) -> Option<PricedItem> {
        match &self.body {
            Body::Price(popup) => Some(popup.update(cx, PricePopup::edited_item)),
            _ => None,
        }
    }

    #[cfg(test)]
    pub(in crate::windows::overlay) fn price_popup(&self) -> Option<Entity<PricePopup>> {
        match &self.body {
            Body::Price(popup) => Some(popup.clone()),
            _ => None,
        }
    }

    pub(super) fn close(&self, cx: &mut App) {
        self.tell(cx, |overlay, _, cx| overlay.close_card(cx));
    }
}

/// Gives `event` to the window in place of the event that it handles now.
fn replace_event(event: impl InputEvent, window: &Window, cx: &mut App) {
    cx.stop_propagation();
    let event = event.to_platform_input();
    window.defer(cx, move |window, cx| {
        window.dispatch_event(event, cx);
    });
}

impl Render for CardView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let content = match &self.body {
            Body::Notice(text) => messages::notice(text, cx),
            Body::Live(notice) => messages::live(notice, cx),
            Body::Permission => messages::permission(cx),
            Body::Price(popup) => self.price(popup, cx),
        };
        let price_width = match &self.body {
            Body::Price(popup) => Some(card_width(popup.read(cx).related().is_some())),
            _ => None,
        };
        let max_height = self.place.max_height();
        let theme = Theme::get(cx);
        let view = cx.weak_entity();
        let card = div()
            .id("overlay-card")
            .bg(theme.colors.surface)
            .border(theme.border.width)
            .border_color(theme.colors.border_strong)
            .map(|card| {
                if let Some(width) = price_width {
                    card.flex_none().w(width).h(max_height)
                } else {
                    card.max_w(CARD_WIDTH)
                        .max_h(max_height)
                        .overflow_y_scroll()
                        .rounded(theme.border.panel_radius)
                }
            })
            .on_mouse_move(cx.listener(|view, _, window, cx| {
                if !window.is_window_active() {
                    view.tell(cx, |overlay, number, cx| overlay.enter_card(number, cx));
                }
            }))
            .capture_any_mouse_down(cx.listener(|view, event, window, cx| {
                view.press_mouse(event, window, cx);
            }))
            .capture_any_mouse_up(cx.listener(|view, event, window, cx| {
                view.release_mouse(event, window, cx);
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
                } else if !event.is_held
                    && let Ok(key) = overlay_key(&event.keystroke)
                {
                    view.tell(cx, move |overlay, _, cx| overlay.press_in_price(key, cx));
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
