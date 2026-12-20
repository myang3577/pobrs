//! The art behind the `PoE` 1 Atlas tree: its rings around the start node.

use super::art_at;
use crate::art::TreeArt;
use crate::draw::frame::Frame;
use crate::draw::items::DrawItem;
use crate::layout::AtlasLayout;

/// The sprite of the Atlas background, in `atlasBackground`.
const ATLAS_BACKGROUND: &str = "AtlasPassiveBackground";

/// Pushes the Atlas background, centered on the start node, once its sheet has loaded.
pub(super) fn push_atlas_background(
    out: &mut Vec<DrawItem>,
    frame: &Frame<'_>,
    art: &TreeArt,
    atlas: &AtlasLayout,
) {
    let Some(start) = frame.graph.node(atlas.start_node) else {
        return;
    };
    let Some(sprite) = art.ready_sprite("atlasBackground", ATLAS_BACKGROUND) else {
        return;
    };
    let size = sprite.tree_size(art.game(), None);
    out.extend(art_at(frame, sprite, start.position, size).map(DrawItem::Sprite));
}
