//! The short messages of the overlay.

use gpui::{AnyElement, App, Context, FontWeight, IntoElement, ParentElement, Styled, div, px};
use rubigo::{Button, Icon, IconName, Theme};

use super::view::CardView;
use crate::windows::overlay::live::LiveNotice;

/// The page of System Settings where the user lets pobrs send keys.
pub(super) const PERMISSION_PAGE: &str =
    "x-apple.systempreferences:com.apple.preference.security?Privacy_Accessibility";

/// Tells `text`.
pub(super) fn notice(text: &'static str, cx: &App) -> AnyElement {
    let color = Theme::get(cx).colors.text_muted;
    div()
        .flex()
        .items_center()
        .gap(px(10.))
        .px(px(14.))
        .py(px(12.))
        .child(Icon::new(IconName::Info).size(px(18.)).color(color))
        .child(text)
        .into_any_element()
}

/// Tells that the overlay is on, with its two main keys.
pub(super) fn live(notice: &LiveNotice, cx: &App) -> AnyElement {
    let theme = Theme::get(cx);
    let price = notice
        .check_price
        .map(|key| format!("{key} checks a price."));
    let settings = notice
        .open_settings
        .map(|key| format!("{key} opens the settings."));
    let help: Vec<String> = price.into_iter().chain(settings).collect();
    div()
        .flex()
        .flex_col()
        .items_center()
        .gap(px(2.))
        .px(px(20.))
        .py(px(12.))
        .child(
            div()
                .text_size(px(16.))
                .font_weight(FontWeight::SEMIBOLD)
                .child("The pobrs overlay is on"),
        )
        .child(
            div()
                .text_color(theme.colors.text_muted)
                .child(help.join(" ")),
        )
        .into_any_element()
}

/// Asks for the permission to send keys. Only macOS needs it.
pub(super) fn permission(cx: &mut Context<CardView>) -> AnyElement {
    let buttons = div()
        .flex()
        .gap(px(8.))
        .pt(px(12.))
        .child(
            Button::new("overlay-open-settings", "Open System Settings")
                .primary()
                .on_click(cx.listener(|view, _, _, cx| {
                    view.tell(cx, |overlay, _, cx| overlay.ask_for_permission(cx));
                })),
        )
        .child(
            Button::new("overlay-not-now", "Not now")
                .on_click(cx.listener(|view, _, _, cx| view.close(cx))),
        );
    div()
        .flex()
        .flex_col()
        .gap(px(4.))
        .p(px(16.))
        .child(
            div()
                .text_size(px(16.))
                .font_weight(FontWeight::SEMIBOLD)
                .child("Let pobrs send keys to the game"),
        )
        .child(div().text_color(Theme::get(cx).colors.text_muted).child(
            "macOS needs your permission once. Turn on pobrs under Accessibility, then \
                     press the key again.",
        ))
        .child(buttons)
        .into_any_element()
}
