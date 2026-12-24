//! The icon of an option: the art of the game, or else a line icon.

use gpui::{
    Div, Hsla, ObjectFit, ParentElement, Pixels, Styled, StyledImage, div, img, prelude::*, px,
    white,
};
use rubigo::Icon;

use super::super::ConfigTab;
use super::super::page::Entry;
use super::art::ART_SIZE;

/// Size of a line icon in the place of the art of a tile or a row.
const LINE_ICON_SIZE: f32 = 18.;
/// Opacity of the art of an option that is off.
const OFF_OPACITY: f32 = 0.55;

impl ConfigTab {
    /// The icon of a tile or a row. A line icon has the space of the art, so that all names
    /// align. The art shows in full color while the option is `on`.
    pub(super) fn render_icon(&self, entry: &Entry, color: Hsla, on: bool) -> Div {
        self.render_art(entry, px(ART_SIZE), on).unwrap_or_else(|| {
            div()
                .flex()
                .flex_none()
                .items_center()
                .justify_center()
                .size(px(ART_SIZE))
                .child(Icon::new(entry.icon).size(px(LINE_ICON_SIZE)).color(color))
        })
    }

    /// The art of `entry` in a round frame of `size`. `None` when the option has no art, or it
    /// has not loaded.
    pub(super) fn render_art(&self, entry: &Entry, size: Pixels, on: bool) -> Option<Div> {
        let image = self.art.image(entry.art?)?;
        let id = entry.option.option.id.clone();
        Some(
            div()
                .debug_selector(move || format!("config-art-{id}"))
                .relative()
                .flex_none()
                .size(size)
                .opacity(if on { 1. } else { OFF_OPACITY })
                .child(
                    img(image)
                        .size_full()
                        .object_fit(ObjectFit::Cover)
                        .rounded_full(),
                )
                .child(
                    div()
                        .absolute()
                        .inset_0()
                        .rounded_full()
                        .border_1()
                        .border_color(white().opacity(0.25)),
                ),
        )
    }
}
