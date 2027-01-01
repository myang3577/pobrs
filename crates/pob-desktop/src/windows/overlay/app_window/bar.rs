//! The bar above the app over the game. It takes the place of the title bar of a window.

use gpui::{
    Context, FontWeight, IntoElement, ParentElement, Render, Styled, WeakEntity, Window, div,
    prelude::*, px,
};
use pob_session::Sessions;
use pob_session::settings::overlay::OverlayAction;
use rubigo::{Button, Icon, IconName, Theme};

use crate::rail::Page;
use crate::windows::overlay::Overlay;

pub(super) struct AppBar {
    sessions: Sessions,
    overlay: WeakEntity<Overlay>,
}

impl AppBar {
    pub(super) const fn new(sessions: Sessions, overlay: WeakEntity<Overlay>) -> Self {
        Self { sessions, overlay }
    }
}

impl Render for AppBar {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = Theme::get(cx);
        let key = self.sessions.overlay().key(OverlayAction::OpenApp);
        div()
            .debug_selector(|| "overlay-app-bar".to_owned())
            .flex()
            .flex_none()
            .items_center()
            .gap(px(8.))
            .h(px(36.))
            .pl(px(18.))
            .pr(px(6.))
            .bg(theme.colors.surface)
            .border_b(theme.border.width)
            .border_color(theme.colors.hairline)
            .text_size(theme.text.compact)
            .child(
                Icon::new(Page::Overlay.icon())
                    .size(px(16.))
                    .color(Page::Overlay.hue()),
            )
            .child(
                div()
                    .flex_1()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child("pobrs"),
            )
            .child(
                div()
                    .text_color(theme.colors.text_dim)
                    .child(key.to_string()),
            )
            .child(
                Button::new("overlay-app-close", "Back to the game")
                    .icon_only(IconName::X)
                    .compact()
                    .on_click(cx.listener(|bar, _, _, cx| {
                        let overlay = bar.overlay.clone();
                        cx.defer(move |cx| {
                            let _ = overlay.update(cx, Overlay::close_app);
                        });
                    })),
            )
    }
}
