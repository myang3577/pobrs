//! The nodes as sprites: the icon, the frame, the socketed jewel, and the rings around them.

use super::{RING_GAP, push_path_and_hover, ring};
use crate::art::{Sprite, TreeArt};
use crate::color::Rgba;
use crate::draw::frame::Frame;
use crate::draw::items::{DrawItem, Fill, Glow, Segment, Shape, SpriteDraw, Stroke};
use crate::geometry::{Point, Size, is_box_offscreen, is_offscreen};
use crate::layout::{GraphNode, NodeStyle};

/// How far the art of a class start reaches from its center, in tree units. It is well past
/// its ring radius.
const START_ART_REACH: f64 = 340.0;
/// The art of other nodes reaches this share of the ring radius.
const NODE_CULL_MARGIN: f64 = 1.8;

/// The dark disc inside the frame of a skill without an icon, such as a `PoE` 1 cluster jewel
/// small passive, so that the frame does not look hollow.
const EMPTY_SKILL_DISC: Rgba = Rgba::rgb(0x16, 0x1a, 0x22);
/// The radius of the empty skill disc, as a share of the smaller side of the frame.
const EMPTY_SKILL_DISC_RATIO: f64 = 0.36;

/// Below this icon radius in pixels, a framed icon draws without the circular clip, a little
/// smaller, so that its corners stay under the opaque frame. The frame then hides the corners,
/// and the renderer saves a clip for each of thousands of small icons on a zoomed-out tree.
const MIN_CLIPPED_ICON_RADIUS: f64 = 10.0;
/// The share of the circle side that an unclipped icon fills.
const UNCLIPPED_ICON_SHARE: f64 = 0.84;

/// The Legion mark of a node that a timeless jewel conquers sits at this share of the ring.
const CONQUERED_SHARE: f64 = 0.9;
const CONQUERED_WIDTH: f64 = 3.0;
const CONQUERED_GLOW: f64 = 12.0;
/// The mark of a node that the jewel gives new stats in place of its own.
const CONQUERED_REPLACED: Rgba = Rgba::from_rgba8(214, 48, 49, 0.9);
/// The mark of a node that the jewel adds stats to.
const CONQUERED_ADDED: Rgba = Rgba::from_rgba8(245, 197, 66, 0.85);

/// A sprite whose sheet has loaded, and its size in pixels.
#[derive(Debug, Clone, Copy)]
struct Placed<'a> {
    sprite: &'a Sprite,
    size: Size,
}

impl Placed<'_> {
    /// The sprite at `size`, centered on `center`.
    fn draw(&self, center: Point, size: Size) -> SpriteDraw {
        SpriteDraw::centered(self.sprite, center, size)
    }
}

/// The sprite of `part` at the camera `scale`, once its sheet has loaded.
fn place<'a>(art: &TreeArt, part: Option<(&'a Sprite, Size)>, scale: f64) -> Option<Placed<'a>> {
    let (sprite, size) = part?;
    art.loaded_size(sprite.image)?;
    Some(Placed {
        sprite,
        size: size.scaled(scale),
    })
}

/// A sprite that the manifest has but whose sheet has not loaded.
fn is_pending(art: &TreeArt, part: Option<(&Sprite, Size)>) -> bool {
    part.is_some_and(|(sprite, _)| art.loaded_size(sprite.image).is_none())
}

/// Pushes the art behind each allocated mastery and notable that shows, unless it is off the
/// view. It draws before all nodes, as it is larger than a node and must not cover the nodes
/// next to it.
pub(super) fn push_effects(out: &mut Vec<DrawItem>, frame: &Frame<'_>) {
    let Some(art) = frame.art else {
        return;
    };
    let scale = frame.camera.scale;
    for node in frame.graph.nodes() {
        let id = node.id;
        if node.active_effect_image.is_none() || !frame.is_allocated(id) || !frame.is_shown(id) {
            continue;
        }
        let on_path = frame.path.contains(&id);
        let picked = art.node_art(
            frame.graph,
            frame.build,
            node,
            frame.hover,
            on_path,
            frame.unseen_path_tint,
        );
        let center = frame.project(node.position);
        if let Some(effect) = place(art, picked.effect, scale)
            && !is_box_offscreen(center, effect.size, frame.size)
        {
            out.push(DrawItem::Sprite(effect.draw(center, effect.size)));
        }
    }
}

fn node_screen_bounds(frame: &Frame<'_>, node: &GraphNode) -> Option<(Point, f64)> {
    let scale = frame.camera.scale;
    let center = frame.project(node.position);
    let radius = frame.node_radius(node) * scale;
    let reach = if node.kind == NodeStyle::Start {
        radius.max(START_ART_REACH * scale)
    } else {
        radius * NODE_CULL_MARGIN
    };
    (!is_offscreen(center, reach, frame.size)).then_some((center, radius))
}

fn push_picked_sprites(
    out: &mut Vec<DrawItem>,
    art: &TreeArt,
    picked: &crate::art::NodeArt<'_>,
    center: Point,
    scale: f64,
    tint_icon: bool,
) -> bool {
    if picked.hidden {
        return true;
    }
    if is_pending(art, picked.icon)
        || is_pending(art, picked.frame)
        || is_pending(art, picked.badge)
    {
        return false;
    }
    let icon = place(art, picked.icon, scale);
    let framed = place(art, picked.frame, scale);
    if icon.is_none() && framed.is_none() {
        return false;
    }
    let icon_tint = tint_icon.then_some(picked.frame_tint).flatten();
    if picked.frame_under_icon
        && let Some(framed) = framed
    {
        out.push(DrawItem::Sprite(SpriteDraw {
            tint: picked.frame_tint,
            ..framed.draw(center, framed.size)
        }));
    }
    match (icon, framed) {
        (Some(icon), _) if picked.clip_icon => {
            push_round_icon(out, icon, center, framed.is_some(), icon_tint);
        }
        (Some(icon), _) => out.push(DrawItem::Sprite(SpriteDraw {
            tint: icon_tint,
            ..icon.draw(center, icon.size)
        })),
        (None, Some(framed)) if picked.clip_icon => push_empty_skill_disc(out, framed, center),
        (None, _) => {}
    }
    if !picked.frame_under_icon
        && let Some(framed) = framed
    {
        out.push(DrawItem::Sprite(SpriteDraw {
            tint: picked.frame_tint,
            ..framed.draw(center, framed.size)
        }));
    }
    if let Some(jewel) = place(art, picked.jewel, scale) {
        out.push(DrawItem::Sprite(jewel.draw(center, jewel.size)));
    }
    if let Some(badge) = place(art, picked.badge, scale) {
        out.push(DrawItem::Sprite(badge.draw(center, badge.size)));
    }
    true
}

/// Pushes the sprites of the node and its rings. Returns false when the art of the node is
/// missing or a sheet of it has not loaded: the caller then draws the plain node. A node off
/// the view, or that the art hides, such as a `PoE` 2 class start, pushes nothing.
pub(super) fn push_sprite_node(
    out: &mut Vec<DrawItem>,
    frame: &Frame<'_>,
    art: &TreeArt,
    node: &GraphNode,
) -> bool {
    let Some((center, radius)) = node_screen_bounds(frame, node) else {
        return true;
    };
    let on_path = frame.path.contains(&node.id);
    let picked = art.node_art(
        frame.graph,
        frame.build,
        node,
        frame.hover,
        on_path,
        frame.unseen_path_tint,
    );
    if !push_picked_sprites(out, art, &picked, center, frame.camera.scale, false) {
        return false;
    }
    if !picked.hidden {
        push_rings(out, frame, node, center, radius);
    }
    true
}

/// Pushes green-tinted sprites for a compare-only node outside the active graph. Returns `false`
/// when art is unavailable so the caller can fall back to the plain green shape.
pub(super) fn push_compare_only_sprite(
    out: &mut Vec<DrawItem>,
    frame: &Frame<'_>,
    art: &TreeArt,
    node: &GraphNode,
) -> bool {
    let Some((center, _)) = node_screen_bounds(frame, node) else {
        return true;
    };
    let picked = art.compare_only_node_art(node);
    push_picked_sprites(out, art, &picked, center, frame.camera.scale, true)
}

/// Pushes the icon inside its circle. A small framed icon draws inset instead of clipped.
fn push_round_icon(
    out: &mut Vec<DrawItem>,
    icon: Placed<'_>,
    center: Point,
    framed: bool,
    tint: Option<crate::art::Tint>,
) {
    let radius = icon.size.width.min(icon.size.height) / 2.0;
    if framed && radius < MIN_CLIPPED_ICON_RADIUS {
        let side = radius * 2.0 * UNCLIPPED_ICON_SHARE;
        out.push(DrawItem::Sprite(SpriteDraw {
            tint,
            ..icon.draw(center, Size::new(side, side))
        }));
        return;
    }
    let side = radius * 2.0;
    out.push(DrawItem::Sprite(SpriteDraw {
        clip_circle: true,
        tint,
        ..icon.draw(center, Size::new(side, side))
    }));
}

fn push_empty_skill_disc(out: &mut Vec<DrawItem>, framed: Placed<'_>, center: Point) {
    let radius = framed.size.width.min(framed.size.height) * EMPTY_SKILL_DISC_RATIO;
    out.push(DrawItem::Fill(Fill {
        shape: Shape::Circle { center, radius },
        color: EMPTY_SKILL_DISC,
    }));
}

/// Pushes the rings around a sprite node of ring `radius` pixels, in drawing order: the weapon
/// set ring of an allocated node, the Legion mark of a conquered node, then the path and hover
/// rings.
fn push_rings(
    out: &mut Vec<DrawItem>,
    frame: &Frame<'_>,
    node: &GraphNode,
    center: Point,
    radius: f64,
) {
    let id = node.id;
    if frame.is_allocated(id)
        && let Some(set) = frame.build.weapon_sets.set_of(id)
    {
        out.push(ring(center, radius, set.edge_color()));
    }
    if let Some(timeless) = frame.build.annotations.timeless.get(&id) {
        out.push(conquered_mark(
            center,
            radius * CONQUERED_SHARE,
            timeless.replaced,
        ));
    }
    push_path_and_hover(out, frame, id, center, radius + RING_GAP);
}

/// The glowing Legion mark of a node that a timeless jewel conquers: crimson when the jewel
/// puts new stats in place of the stats of the node, gold when it adds stats.
fn conquered_mark(center: Point, radius: f64, replaced: bool) -> DrawItem {
    let color = if replaced {
        CONQUERED_REPLACED
    } else {
        CONQUERED_ADDED
    };
    DrawItem::Stroke(Stroke {
        glow: Some(Glow {
            color,
            blur: CONQUERED_GLOW,
        }),
        ..Stroke::solid(
            vec![Segment::Circle { center, radius }],
            color,
            CONQUERED_WIDTH,
        )
    })
}
