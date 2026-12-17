//! The rings of the power report and of the search: the heatmap rings, the focus ring, and the
//! search match rings.

use super::{RingStyle, halo_of, ring_around};
use crate::color::Rgba;
use crate::draw::frame::Frame;
use crate::draw::items::{DrawItem, Glow};
use crate::draw::palette::{MATCH, MATCH_CURRENT};

const POWER_RING_GAP: f64 = 6.0;
const POWER_RING_WIDTH: f64 = 3.0;
/// The ring of the node that a power report row focused. It draws outside a search ring.
const FOCUS: Rgba = Rgba::rgb(0xff, 0x4f, 0xd8);
const FOCUS_RING_GAP: f64 = 14.0;
const MIN_FOCUS_RING_RADIUS: f64 = 15.0;
const FOCUS_GLOW: f64 = 10.0;
/// The smallest radius of a search ring, so that matches stay visible when zoomed out.
const MIN_MATCH_RING_RADIUS: f64 = 7.0;
const MATCH_RING_GAP: f64 = 4.0;
const MATCH_RING_WIDTH: f64 = 2.0;
const MATCH_GLOW: f64 = 10.0;

/// Pushes a ring outside each unallocated candidate node of the power report. Allocated nodes
/// keep their look.
pub(in crate::draw) fn push_power_rings(out: &mut Vec<DrawItem>, frame: &Frame<'_>) {
    for &(id, color) in &frame.build.power {
        if frame.is_allocated(id) {
            continue;
        }
        if let Some(halo) = halo_of(frame, id, POWER_RING_GAP) {
            RingStyle::solid(color, POWER_RING_WIDTH).push(out, halo);
        }
    }
}

/// Pushes the rings of the search matches, above all nodes. Locked nodes, which do not show,
/// get none.
pub(in crate::draw) fn push_matches(out: &mut Vec<DrawItem>, frame: &Frame<'_>) {
    if !frame.marks {
        return;
    }
    let glow = Some(Glow {
        color: MATCH,
        blur: MATCH_GLOW,
    });
    let ring = RingStyle {
        glow,
        ..RingStyle::solid(MATCH, MATCH_RING_WIDTH)
    };
    let current = RingStyle {
        color: MATCH_CURRENT,
        ..ring
    };
    for &id in &frame.build.matches {
        if !frame.is_shown(id) {
            continue;
        }
        let Some((center, radius)) = ring_around(frame, id, MATCH_RING_GAP, MIN_MATCH_RING_RADIUS)
        else {
            continue;
        };
        ring.push(out, (center, radius));
        if frame.build.current_match == Some(id) {
            current.push(out, (center, radius + MATCH_RING_GAP));
        }
    }
}

/// Pushes the focus ring of the node that a power report row focused, above all other rings.
pub(in crate::draw) fn push_power_focus(out: &mut Vec<DrawItem>, frame: &Frame<'_>) {
    if !frame.marks {
        return;
    }
    let Some(id) = frame.build.focused else {
        return;
    };
    let Some(ring) = ring_around(frame, id, FOCUS_RING_GAP, MIN_FOCUS_RING_RADIUS) else {
        return;
    };
    let glow = Some(Glow {
        color: FOCUS,
        blur: FOCUS_GLOW,
    });
    RingStyle {
        glow,
        ..RingStyle::solid(FOCUS, POWER_RING_WIDTH)
    }
    .push(out, ring);
}
