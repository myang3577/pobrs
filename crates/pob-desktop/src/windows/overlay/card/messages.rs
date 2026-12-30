//! The short messages of the overlay.

use std::sync::{Arc, LazyLock};

use gpui::{
    AnyElement, App, Context, Div, FontWeight, Image, ImageFormat, IntoElement, div, img,
    prelude::*, px,
};
use pob_session::settings::overlay::OverlayKey;
use rubigo::{Button, Icon, IconName, Theme};

use super::view::CardView;
use crate::widgets::colors;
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

/// The icon of pobrs without the space around it.
static APP_ICON: LazyLock<Arc<Image>> = LazyLock::new(|| {
    let bytes = include_bytes!("../../../../icons/app.png");
    Arc::new(Image::from_bytes(ImageFormat::Png, bytes.to_vec()))
});

/// What `key` does.
fn key_help(key: OverlayKey, action: &'static str, cx: &App) -> Div {
    let theme = Theme::get(cx);
    div()
        .debug_selector(move || format!("live-key: {key}"))
        .flex()
        .items_center()
        .gap(px(6.))
        .child(
            div()
                .px(px(6.))
                .rounded(px(4.))
                .bg(theme.colors.raised)
                .border(theme.border.width)
                .border_color(theme.colors.border_strong)
                .text_color(theme.colors.text)
                .font_weight(FontWeight::SEMIBOLD)
                .child(key.to_string()),
        )
        .child(action)
}

/// Tells that another app has `keys`, and what the user can do.
fn refused(keys: &[OverlayKey], cx: &App) -> Div {
    let theme = Theme::get(cx);
    div()
        .debug_selector(|| "live-refused".to_owned())
        .flex()
        .flex_col()
        .text_size(theme.text.small)
        .child(div().text_color(colors::warn()).child(refused_text(keys)))
        .child(
            div()
                .text_color(theme.colors.text_muted)
                .child("Close that app, or pick other keys on the Overlay page in pobrs."),
        )
}

fn refused_text(keys: &[OverlayKey]) -> String {
    let names: Vec<String> = keys.iter().map(ToString::to_string).collect();
    let names = match names.as_slice() {
        [first @ .., last] if !first.is_empty() => format!("{} and {last}", first.join(", ")),
        names => names.concat(),
    };
    format!("Another app already uses {names}.")
}

/// Tells that the overlay is on, with its two main keys and the keys that do not work.
pub(super) fn live(notice: &LiveNotice, cx: &App) -> AnyElement {
    let theme = Theme::get(cx);
    let price = notice.check_price.map(|key| (key, "Price check"));
    let settings = notice.open_settings.map(|key| (key, "Settings"));
    let keys: Vec<Div> = price
        .into_iter()
        .chain(settings)
        .map(|(key, action)| key_help(key, action, cx))
        .collect();
    let keys = (!keys.is_empty()).then(|| {
        div()
            .flex()
            .flex_wrap()
            .gap_x(px(14.))
            .gap_y(px(4.))
            .text_size(theme.text.small)
            .text_color(theme.colors.text_muted)
            .whitespace_nowrap()
            .children(keys)
    });
    div()
        .flex()
        .items_center()
        .gap(px(12.))
        .pl(px(10.))
        .pr(px(16.))
        .py(px(10.))
        .child(img(Arc::clone(&APP_ICON)).size(px(44.)).flex_none())
        .child(
            div()
                .min_w_0()
                .flex()
                .flex_col()
                .gap(px(5.))
                .child(
                    div()
                        .font_family(theme.text.heading_family.clone())
                        .text_size(px(16.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .child("pobrs overlay is on"),
                )
                .children(keys)
                .children((!notice.refused.is_empty()).then(|| refused(&notice.refused, cx))),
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

#[cfg(test)]
mod tests {
    use pob_session::settings::overlay::{OverlayKey, OverlayKeyError};

    use super::refused_text;

    #[test]
    fn the_notice_names_each_refused_key() -> Result<(), OverlayKeyError> {
        let keys = ["Shift+Space", "Ctrl+D", "F5"].map(str::parse::<OverlayKey>);
        let keys = keys.into_iter().collect::<Result<Vec<_>, _>>()?;
        for (count, text) in [
            (1, "Another app already uses Shift+Space."),
            (2, "Another app already uses Shift+Space and Ctrl+D."),
            (3, "Another app already uses Shift+Space, Ctrl+D and F5."),
        ] {
            assert_eq!(refused_text(&keys[..count]), text);
        }
        Ok(())
    }
}
