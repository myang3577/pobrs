//! The chosen fossils of a `PoE` 1 item, which one resonator uses together.

use gpui::{
    AnyElement, Context, Div, ParentElement, SharedString, Styled, Window, div, prelude::*, px,
};
use rubigo::{Button, IconName, Theme};

use super::{Craft, MethodList, UseMethod};
use crate::widgets::form::muted;

/// The most sockets of a resonator.
const MAX_FOSSILS: usize = 4;
/// Side of the art of a chosen fossil.
const ART_SIDE: f32 = 26.;

impl MethodList {
    /// Adds `fossil` to the choice, or takes it out. A full resonator takes no more.
    pub(super) fn toggle_fossil(&mut self, fossil: String, cx: &mut Context<Self>) {
        if self.fossils.contains(&fossil) {
            self.fossils.retain(|own| *own != fossil);
        } else if self.fossils.len() < MAX_FOSSILS {
            self.fossils.push(fossil);
        }
        self.reload(cx);
    }

    /// The chosen fossils with the button that uses them. `None` when there are none.
    pub(super) fn render_fossils(&self, window: &Window, cx: &mut Context<Self>) -> Option<Div> {
        if self.fossils.is_empty() {
            return None;
        }
        let arts = self.state.read(cx).art();
        let art: Vec<AnyElement> = self
            .fossils
            .iter()
            .map(|fossil| arts.draw(Some(fossil), ART_SIDE, IconName::Gem, window, cx))
            .collect();
        let mix = self.catalog.fossils.as_ref();
        let method = mix.and_then(|mix| mix.method.clone());
        let blocked = mix.and_then(|mix| mix.blocked);
        let text: SharedString = match (mix, blocked) {
            (_, Some(reason)) => reason.to_string().into(),
            (Some(mix), None) => mix.cost_text.clone().into(),
            (None, None) => SharedString::default(),
        };
        let theme = Theme::get(cx);
        Some(
            div()
                .flex_none()
                .flex()
                .items_center()
                .gap(px(8.))
                .p(px(8.))
                .rounded(theme.border.radius)
                .border(theme.border.width)
                .border_color(theme.colors.hairline)
                .children(art)
                .child(
                    muted(text, cx)
                        .debug_selector(|| "craft-fossil-text".to_owned())
                        .flex_1()
                        .min_w_0()
                        .text_size(theme.text.small),
                )
                .child(
                    Button::new("craft-fossils-clear", "Clear")
                        .compact()
                        .on_click(cx.listener(|list, _, _, cx| {
                            list.fossils.clear();
                            list.reload(cx);
                        })),
                )
                .child(
                    Button::new("craft-fossils-use", "Use")
                        .primary()
                        .compact()
                        .disabled(method.is_none() || blocked.is_some())
                        .on_click(cx.listener(move |_, _, _, cx| {
                            if let Some(method) = method.clone() {
                                cx.emit(UseMethod(Craft::Method(method)));
                            }
                        })),
                ),
        )
    }
}
