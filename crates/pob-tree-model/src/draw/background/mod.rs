//! The art under the edges: the background tile, the class and ascendancy art or the Atlas
//! background, the group backgrounds, and the art of the image-only nodes.

mod atlas;
mod class_art;
mod flavour;
#[cfg(test)]
mod tests;

use pob_core::Game;

pub use self::flavour::{FlavourText, flavour_texts};
use super::frame::Frame;
use super::items::{DrawItem, SpriteDraw};
use crate::art::{Sprite, TreeArt};
use crate::geometry::{Point, Rect, Size, is_box_offscreen};
use crate::layout::{GroupBackground, ImageNode};
use crate::path::locked::is_unlocked;

/// Upstream draws the art of a `PoE` 2 image-only node 380 tree units around it, at 15% alpha.
const IMAGE_NODE_RADIUS: f64 = 380.0;
const IMAGE_NODE_ALPHA: f32 = 0.15;

/// Pushes the art under the edges. Nothing without art. Art that is missing or still loads is
/// left out.
pub(super) fn push_background(out: &mut Vec<DrawItem>, frame: &Frame<'_>) {
    let Some(art) = frame.art else {
        return;
    };
    if let Some(tile) = art.background_tile(frame.camera) {
        out.push(DrawItem::Tile(tile));
    }
    match (frame.graph.atlas(), art.game()) {
        (Some(layout), _) => atlas::push_atlas_background(out, frame, art, layout),
        (None, Game::Poe1) => class_art::push_poe1_class_art(out, frame, art),
        (None, Game::Poe2) => class_art::push_poe2_class_art(out, frame, art),
    }
    for group in frame.graph.group_backgrounds() {
        push_group_background(out, frame, art, group);
    }
    for image_node in frame.graph.image_nodes() {
        push_image_node(out, frame, art, image_node);
    }
}

/// `sprite` drawn `tree_size` tree units large around the tree point `at`, unless it misses
/// the view.
fn art_at(frame: &Frame<'_>, sprite: &Sprite, at: Point, tree_size: Size) -> Option<SpriteDraw> {
    let center = frame.project(at);
    let size = tree_size.scaled(frame.camera.scale);
    (!is_box_offscreen(center, size, frame.size))
        .then(|| SpriteDraw::centered(sprite, center, size))
}

/// The art behind a group. A half image draws above the group center, then mirrored below
/// it, as upstream `PassiveTreeView.lua`.
fn push_group_background(
    out: &mut Vec<DrawItem>,
    frame: &Frame<'_>,
    art: &TreeArt,
    group: &GroupBackground,
) {
    let Some(sprite) = art.ready_sprite("groupBackground", &group.image) else {
        return;
    };
    let size = sprite
        .tree_size(art.game(), None)
        .scaled(frame.camera.scale);
    let center = frame.project(group.center);
    let extent = if group.is_half_image {
        Size::new(size.width, size.height * 2.0)
    } else {
        size
    };
    if is_box_offscreen(center, extent, frame.size) {
        return;
    }
    if !group.is_half_image {
        out.push(DrawItem::Sprite(SpriteDraw::centered(sprite, center, size)));
        return;
    }
    let left = center.x - size.width / 2.0;
    let upper = Rect {
        origin: Point::new(left, center.y - size.height),
        size,
    };
    let lower = Rect {
        origin: Point::new(left, center.y),
        size,
    };
    out.push(DrawItem::Sprite(SpriteDraw::new(
        sprite.image,
        sprite.rect,
        upper,
    )));
    out.push(DrawItem::Sprite(SpriteDraw {
        flip_y: true,
        ..SpriteDraw::new(sprite.image, sprite.rect, lower)
    }));
}

/// The art of an image-only node. Upstream hides it while its unlock constraint is unmet.
fn push_image_node(
    out: &mut Vec<DrawItem>,
    frame: &Frame<'_>,
    art: &TreeArt,
    image_node: &ImageNode,
) {
    let allocated = &frame.build.allocated;
    if !is_unlocked(&image_node.unlock_nodes, allocated, frame.unseen_path_hover) {
        return;
    }
    let Some(sprite) = art.ready_sprite("masteryActiveEffect", &image_node.image) else {
        return;
    };
    let tree_size = sprite.tree_size(art.game(), Some(IMAGE_NODE_RADIUS));
    if let Some(draw) = art_at(frame, sprite, image_node.position, tree_size) {
        out.push(DrawItem::Sprite(SpriteDraw {
            alpha: IMAGE_NODE_ALPHA,
            ..draw
        }));
    }
}
