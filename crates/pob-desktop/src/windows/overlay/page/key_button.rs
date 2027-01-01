//! The button that shows a key and records another one.

use gpui::{Context, FontWeight, IntoElement, Role, div, prelude::*, px};
use pob_session::settings::overlay::{OverlayAction, OverlayKey};
use rubigo::{FocusableRow, Theme, outline};

use super::OverlayPage;
use super::record::KeyTarget;

const WIDTH: f32 = 130.;
/// The width of the line around the button while it records.
const RECORDING_LINE: f32 = 2.;

/// The debug name of the button of `target`.
fn selector(target: KeyTarget) -> String {
    match target {
        KeyTarget::Action(OverlayAction::CheckPrice) => "overlay-key-price".to_owned(),
        KeyTarget::Action(OverlayAction::OpenWiki) => "overlay-key-wiki".to_owned(),
        KeyTarget::Action(OverlayAction::OpenDatabase) => "overlay-key-database".to_owned(),
        KeyTarget::Action(OverlayAction::OpenApp) => "overlay-key-app".to_owned(),
        KeyTarget::Chat(id) => format!("overlay-key-chat-{id}"),
    }
}

impl OverlayPage {
    /// The button for the key of `target`, which screen readers call `label`.
    pub(super) fn key_button(
        &self,
        target: KeyTarget,
        key: Option<OverlayKey>,
        label: String,
        cx: &Context<Self>,
    ) -> impl IntoElement + use<> {
        let theme = Theme::get(cx);
        let colors = theme.controls.button;
        let records = self.recording_target() == Some(target);
        let text = if records {
            "Press a key…".to_owned()
        } else {
            key.map_or_else(|| "Set key".to_owned(), |key| key.to_string())
        };
        let name = selector(target);
        div()
            .id(name.clone())
            .debug_selector(move || name)
            .role(Role::Button)
            .aria_label(label)
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .w(px(WIDTH))
            .py(theme.space.button_y)
            .rounded(theme.border.radius)
            .bg(colors.bg.normal)
            .font_weight(FontWeight::SEMIBOLD)
            .whitespace_nowrap()
            .cursor_pointer()
            .when_some(self.focus_of(target), |button, focus| {
                button.focusable_row_with(focus, theme)
            })
            .map(|button| {
                if records {
                    button
                        .bg(theme.colors.background)
                        .shadow(outline(theme.colors.accent, px(RECORDING_LINE)))
                } else {
                    button.hover(|style| style.bg(colors.bg.hover))
                }
            })
            .on_click(cx.listener(move |page, _, window, cx| {
                page.start_recording(target, window, cx);
            }))
            .child(text)
    }
}
