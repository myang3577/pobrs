//! The art behind an Atlas tree: the rings around the start node of the `PoE` 1 Atlas, and the
//! art behind each mechanic sub-tree of the `PoE` 2 Atlas.

use super::art_at;
use crate::art::TreeArt;
use crate::draw::frame::Frame;
use crate::draw::items::DrawItem;
use crate::layout::AtlasLayout;

/// The sprite of the `PoE` 1 Atlas background, in `atlasBackground`.
const ATLAS_BACKGROUND: &str = "AtlasPassiveBackground";

/// Tree units per pixel of the `PoE` 1 `atlas-background-3.webp` sheet (zoom `0.3835`, `3976 px`,
/// matching `5184 px` at zoom `0.5`). GGG's data gives no scale for the 3.30 radial Atlas
/// background. At `1.5x` its zoom-normalized size (`3 * 5184 = 15,552` tree units across) its
/// rings line up with the nodes and its outer ring surrounds the outer keystones (~6,910 units
/// from start).
const POE1_ATLAS_BACKGROUND_SCALE: f64 = 1.5 / 0.3835;

/// Pushes the Atlas background, centered on the start node, and the background of each
/// sub-tree at its place and scale, once their sheets have loaded.
pub(super) fn push_atlas_background(
    out: &mut Vec<DrawItem>,
    frame: &Frame<'_>,
    art: &TreeArt,
    atlas: &AtlasLayout,
) {
    if let Some(start) = frame.graph.node(atlas.start_node)
        && let Some(sprite) = art.ready_sprite("atlasBackground", ATLAS_BACKGROUND)
    {
        let size = sprite.original.scaled(POE1_ATLAS_BACKGROUND_SCALE);
        out.extend(art_at(frame, sprite, start.position, size).map(DrawItem::Sprite));
    }
    for subtree in &atlas.subtrees {
        let Some(sprite) = art.ready_sprite("subtreeBackground", &subtree.background) else {
            continue;
        };
        let size = sprite.original.scaled(subtree.background_scale);
        let at = subtree.background_center;
        out.extend(art_at(frame, sprite, at, size).map(DrawItem::Sprite));
    }
}
