//! The item and jewel annotations: the halos of anointed or instilled nodes, the timeless jewel
//! marks, the Split Personality path, and the nodes in the radius of the hovered socket.

use std::f64::consts::FRAC_1_SQRT_2;

use pob_core::Game;

use super::{RingStyle, halo_of};
use crate::color::Rgba;
use crate::draw::frame::Frame;
use crate::draw::items::{DrawItem, Fill, Glow, Shape};
use crate::draw::palette;
use crate::geometry::Point;

/// Amber marks the `PoE` 1 anoints, teal the `PoE` 2 instills.
const ANOINTED: Rgba = Rgba::rgb(0xff, 0x9f, 0x1c);
const INSTILLED: Rgba = Rgba::rgb(0x2e, 0xc4, 0xb6);
/// The nodes between a Split Personality socket and the class start.
/// The nodes in the radius of the hovered socket.
const RADIUS_NODE: Rgba = Rgba::from_rgba8(232, 184, 74, 0.9);
/// A dashed purple ring with a gold badge marks a node that a timeless jewel changes.
const TIMELESS: Rgba = Rgba::rgb(0xa5, 0x5e, 0xea);
const TIMELESS_BADGE: Rgba = Rgba::rgb(0xf5, 0xc5, 0x42);

const HALO_GAP: f64 = 5.0;
const HALO_WIDTH: f64 = 2.5;
const HALO_GLOW: f64 = 8.0;
const CLASS_START_GAP: f64 = 3.0;
const TIMELESS_GAP: f64 = 9.0;
const TIMELESS_DASH: [f64; 2] = [3.0, 3.0];
const BADGE_RADIUS: f64 = 3.0;
const RADIUS_NODE_GAP: f64 = 2.0;
const THIN_WIDTH: f64 = 1.5;

/// The halo color of the nodes that items allocate: anointed in `PoE` 1, instilled in `PoE` 2.
const fn allocated_by_item_color(game: Game) -> Rgba {
    match game {
        Game::Poe1 => ANOINTED,
        Game::Poe2 => INSTILLED,
    }
}

/// Pushes the item and jewel annotations above the nodes: the nodes in the radius of the
/// hovered socket, the Split Personality path, the halos of the nodes that items allocate,
/// and the timeless jewel marks.
pub(in crate::draw) fn push_annotations(out: &mut Vec<DrawItem>, frame: &Frame<'_>) {
    push_hover_annotations(out, frame);
    let index = &frame.build.annotations;
    let class_start = RingStyle::solid(palette::CLASS_START_PATH, HALO_WIDTH);
    for &id in &index.class_start_nodes {
        if let Some(halo) = halo_of(frame, id, CLASS_START_GAP) {
            class_start.push(out, halo);
        }
    }
    let color = allocated_by_item_color(frame.graph.game());
    let glow = Glow {
        color,
        blur: HALO_GLOW,
    };
    let by_item = RingStyle {
        glow: Some(glow),
        ..RingStyle::solid(color, HALO_WIDTH)
    };
    for &id in &index.anointed {
        if let Some(halo) = halo_of(frame, id, HALO_GAP) {
            by_item.push(out, halo);
        }
    }
    let timeless = RingStyle {
        dash: &TIMELESS_DASH,
        ..RingStyle::solid(TIMELESS, THIN_WIDTH)
    };
    for &id in index.timeless.keys() {
        if let Some(halo) = halo_of(frame, id, TIMELESS_GAP) {
            timeless.push(out, halo);
            push_badge(out, halo);
        }
    }
}

/// A gold dot at the upper right of the ring of a node that a timeless jewel changes.
fn push_badge(out: &mut Vec<DrawItem>, (center, radius): (Point, f64)) {
    let offset = radius * FRAC_1_SQRT_2;
    let center = Point::new(center.x + offset, center.y - offset);
    out.push(DrawItem::Fill(Fill {
        shape: Shape::Circle {
            center,
            radius: BADGE_RADIUS,
        },
        color: TIMELESS_BADGE,
    }));
}

/// Pushes the outlines of the nodes in the radius of the hovered socket.
pub(in crate::draw) fn push_hover_annotations(out: &mut Vec<DrawItem>, frame: &Frame<'_>) {
    let Some(hover) = frame.hover else {
        return;
    };
    let Some(nodes) = frame.build.annotations.radius_nodes.get(&hover) else {
        return;
    };
    let style = RingStyle::solid(RADIUS_NODE, THIN_WIDTH);
    for &id in nodes {
        if let Some(halo) = halo_of(frame, id, RADIUS_NODE_GAP) {
            style.push(out, halo);
        }
    }
}
