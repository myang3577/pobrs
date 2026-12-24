//! Equipment slot silhouette icon widget backed by [`GameAssetManifest`].

use gpui::{AnyElement, IntoElement, ObjectFit, SharedString, Styled, StyledImage, img, px};
use pob_data_gen::assets::GameAssetManifest;
use pob_session::BuildView;
use pob_session::assets::resolvers::{SlotItemHint, resolve_slot_icon_path};

use crate::assets::asset_path;

/// Renders a muted silhouette icon for `slot` at `size_px` square when present in `manifest`.
#[must_use]
pub fn render_slot_icon(
    manifest: Option<&GameAssetManifest>,
    slot: &str,
    item: Option<SlotItemHint<'_>>,
    size_px: f32,
) -> Option<AnyElement> {
    let manifest = manifest?;
    let rel = resolve_slot_icon_path(manifest, slot, item)?;
    let path = SharedString::from(asset_path(manifest.game, rel));
    Some(
        img(path)
            .w(px(size_px))
            .h(px(size_px))
            .flex_none()
            .opacity(0.72)
            .object_fit(ObjectFit::Contain)
            .into_any_element(),
    )
}

/// Renders the interface icon `key` of the game at `size_px` square when present in `manifest`.
#[must_use]
pub fn render_ui_icon(
    manifest: Option<&GameAssetManifest>,
    key: &str,
    size_px: f32,
) -> Option<AnyElement> {
    let manifest = manifest?;
    let path = manifest.ui_icons.get(key)?;
    Some(
        img(SharedString::from(asset_path(manifest.game, path)))
            .size(px(size_px))
            .flex_none()
            .into_any_element(),
    )
}

/// The item that `build` equips in `slot`, which picks the icon of a weapon or an off-hand slot.
#[must_use]
pub fn equipped_item_hint<'a>(build: &'a BuildView, slot: &str) -> Option<SlotItemHint<'a>> {
    let item = build.items.iter().find(|item| item.slot == slot)?;
    Some(SlotItemHint {
        title: Some(item.title.as_str()),
        raw: Some(item.raw.as_str()),
    })
}
