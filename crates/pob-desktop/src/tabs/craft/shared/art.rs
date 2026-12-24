//! The in-game art of a base or a crafting item, with an icon in its place when there is none.

use gpui::{AnyElement, App, Entity, IntoElement, ParentElement, Styled, Window, div, px};
use pob_core::Game;
use rubigo::{Icon, IconName, Theme};

use crate::assets::item_art::{base_art_path, item_art_manifest, render_item_art_thumb};
use crate::session::SessionController;

/// Draws the art of the items of one game.
#[derive(Debug, Clone)]
pub(in crate::tabs::craft) struct ItemArt {
    pub(in crate::tabs::craft) session: Entity<SessionController>,
    pub(in crate::tabs::craft) game: Game,
}

impl ItemArt {
    /// The art of the item `base_id` (`BaseItemTypes.Id`) in a square of `side` pixels. `fallback`
    /// shows while the art loads and when the game has none.
    pub(in crate::tabs::craft) fn draw(
        &self,
        base_id: Option<&str>,
        side: f32,
        fallback: IconName,
        window: &Window,
        cx: &mut App,
    ) -> AnyElement {
        let manifest = item_art_manifest(self.session.read(cx).build_session(), self.game);
        let path = manifest
            .zip(base_id)
            .and_then(|(manifest, base_id)| base_art_path(&manifest, base_id));
        let art = path.and_then(|path| render_item_art_thumb(&path, side, window, cx));
        let color = Theme::get(cx).colors.text_dim;
        div()
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .size(px(side))
            .child(art.unwrap_or_else(|| {
                Icon::new(fallback)
                    .size(px(side * 0.6))
                    .color(color)
                    .into_any_element()
            }))
            .into_any_element()
    }
}
