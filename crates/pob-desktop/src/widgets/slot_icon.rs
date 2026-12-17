//! Equipment slot silhouette icon widget backed by [`GameAssetManifest`].

use gpui::{AnyElement, IntoElement, ObjectFit, SharedString, Styled, StyledImage, img, px};
use pob_data_gen::assets::GameAssetManifest;
use pob_workbench::assets::resolvers::{SlotItemHint, resolve_slot_icon_path};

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
