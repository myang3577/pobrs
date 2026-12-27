//! The view of the window: the dimmed game, and the page in a frame.

use gpui::{
    AppContext, Context, Entity, FocusHandle, Focusable, FontWeight, IntoElement, KeyDownEvent,
    MouseButton, ParentElement, Render, Role, Styled, WeakEntity, Window, div, prelude::*, px,
};
use pob_session::Sessions;
use pob_session::settings::overlay::OverlayAction;
use rubigo::{Button, FocusNext, FocusPrevious, Icon, IconName, Theme};

use crate::rail::Page;
use crate::widgets::input::lost_focus::restore_lost_focus;
use crate::windows::overlay::page::{OverlayPage, overlay_key};
use crate::windows::overlay::{Overlay, on_system_close};

/// The largest width of the frame.
const FRAME_WIDTH: f32 = 1000.;
/// The dimmed space that stays above and below the frame.
const MARGIN: f32 = 60.;

pub(super) struct PageView {
    number: u64,
    sessions: Sessions,
    page: Entity<OverlayPage>,
    overlay: WeakEntity<Overlay>,
    focus: FocusHandle,
}

impl PageView {
    pub(super) fn new(
        number: u64,
        sessions: Sessions,
        overlay: WeakEntity<Overlay>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let page = cx.new(|cx| OverlayPage::new(sessions.clone(), window, cx));
        window.focus(&page.focus_handle(cx), cx);
        cx.observe_window_activation(window, |view, window, cx| {
            let active = window.is_window_active();
            let number = view.number;
            let overlay = view.overlay.clone();
            cx.defer(move |cx| {
                let _ = overlay.update(cx, |overlay, _| {
                    if let Some(page) = overlay.open_page_mut(number) {
                        page.has_keyboard = active;
                    }
                });
            });
        })
        .detach();
        on_system_close(window, |view, cx| view.close(cx), cx);
        // The user can remove the row that has the focus.
        cx.on_focus_lost(window, |view, window, cx| {
            restore_lost_focus(|cx| view.page.focus_handle(cx), window, cx);
        })
        .detach();
        Self {
            number,
            sessions,
            page,
            overlay,
            focus: cx.focus_handle(),
        }
    }

    /// Closes the window after the current event, which the window still handles.
    fn close(&self, cx: &mut Context<Self>) {
        let overlay = self.overlay.clone();
        cx.defer(move |cx| {
            let _ = overlay.update(cx, Overlay::close_page);
        });
    }

    /// Closes the window for `Esc` and for the key that opened it. The user can still hold that key
    /// when the window opens.
    fn press(&mut self, event: &KeyDownEvent, cx: &mut Context<Self>) {
        let key = self.sessions.overlay().key(OverlayAction::OpenSettings);
        let is_escape = event.keystroke.key == "escape";
        if !is_escape && overlay_key(&event.keystroke) != Ok(key) {
            return;
        }
        cx.stop_propagation();
        if event.is_held {
            return;
        }
        let overlay = self.overlay.clone();
        cx.defer(move |cx| {
            let _ = overlay.update(cx, |overlay, cx| {
                if !is_escape {
                    if overlay.is_held(key, cx) {
                        return;
                    }
                    // The game gets the keyboard while the user still has the key down.
                    overlay.input.release(key);
                }
                overlay.close_page(cx);
            });
        });
    }
}

impl Render for PageView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = Theme::get(cx);
        let header = div()
            .flex()
            .flex_none()
            .items_center()
            .gap(px(10.))
            .h(px(60.))
            .px(px(24.))
            .bg(theme.colors.surface)
            .rounded_t(theme.border.panel_radius)
            .border_b(theme.border.width)
            .border_color(theme.colors.hairline)
            .child(
                Icon::new(Page::Overlay.icon())
                    .size(px(20.))
                    .color(Page::Overlay.hue()),
            )
            .child(
                div()
                    .flex_1()
                    .font_family(theme.text.heading_family.clone())
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_size(px(20.))
                    .child(Page::Overlay.label()),
            )
            .child(
                Button::new("overlay-page-close", "Close")
                    .icon_only(IconName::X)
                    .on_click(cx.listener(|view, _, _, cx| view.close(cx))),
            );
        let frame = div()
            .id("overlay-page-frame")
            .debug_selector(|| "overlay-page-frame".to_owned())
            .role(Role::Dialog)
            .aria_label(Page::Overlay.label())
            .occlude()
            .flex()
            .flex_col()
            .w_full()
            .max_w(px(FRAME_WIDTH))
            .max_h_full()
            .overflow_hidden()
            .rounded(theme.border.panel_radius)
            .border(theme.border.width)
            .border_color(theme.colors.border_strong)
            .bg(theme.colors.background)
            .child(header)
            .child(self.page.clone());
        div()
            .id("overlay-page-window")
            .size_full()
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .px(px(24.))
            .py(px(MARGIN))
            .bg(theme.colors.backdrop)
            .track_focus(&self.focus)
            .on_key_down(cx.listener(|view, event: &KeyDownEvent, _, cx| view.press(event, cx)))
            .on_action(cx.listener(|_, _: &FocusNext, window, cx| window.focus_next(cx)))
            .on_action(cx.listener(|_, _: &FocusPrevious, window, cx| window.focus_prev(cx)))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|view, _, _, cx| view.close(cx)),
            )
            .font_family(theme.text.family.clone())
            .font_features(theme.text.features.clone())
            .text_size(theme.text.size)
            .text_color(theme.colors.text)
            .child(frame)
    }
}
