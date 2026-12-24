//! Icons of the gems in the group list, the gem fields, and their lists.

use std::sync::Arc;

use gpui::{App, Div, Entity, ParentElement, Styled, Window, div, px};
use pob_data_gen::item_art::ItemArtManifest;

use crate::assets::item_art::{base_art_path, item_art_manifest, render_item_art_thumb};
use crate::session::SessionController;

/// Width of a gem icon in the gem fields and their lists.
pub(in crate::tabs::skills) const FIELD_ICON_PX: f32 = 28.0;
/// Width of a gem icon in the group list.
pub(in crate::tabs::skills) const GROUP_ICON_PX: f32 = 36.0;

/// The item art manifest of the active game.
pub(in crate::tabs::skills) fn gem_art_manifest(
    session: &Entity<SessionController>,
    cx: &App,
) -> Option<Arc<ItemArtManifest>> {
    let session = session.read(cx);
    item_art_manifest(session.build_session(), session.active_game())
}

/// The icon of gem `base_id`, `size` pixels wide. A gem without loaded art gets an empty box of the
/// same size, so the names of a list stay aligned.
pub(in crate::tabs::skills) fn gem_icon(
    manifest: Option<&ItemArtManifest>,
    base_id: Option<&str>,
    size: f32,
    window: &Window,
    cx: &mut App,
) -> Div {
    let icon = manifest
        .zip(base_id)
        .and_then(|(manifest, base_id)| base_art_path(manifest, base_id))
        .and_then(|path| render_item_art_thumb(&path, size, window, cx));
    div().size(px(size)).flex_none().children(icon)
}
