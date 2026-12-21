//! The sprites of each node of the `PoE` 2 Atlas tree, from the categories of the Atlas art.
//!
//! The art of the Atlas is in tree units: a frame draws one tree unit per pixel, and the icon
//! fills the hole of its frame. As on the character tree, the icon of a node that is not
//! allocated, and not named as the hovered node, comes from the half-gray copy of its sheet.

use pob_core::Game;

use super::{NodeArt, NodeArtInput, StateKeys};
use crate::art::TreeArt;
use crate::layout::{NodeStyle, TreeKind};
use crate::radii::NodeRadii;

/// The frames of small passives.
const SMALL_FRAME: StateKeys = [
    "AtlasSmallActive",
    "AtlasSmallCanAllocate",
    "AtlasSmallNormal",
];
/// The frames of notables.
const NOTABLE_FRAME: StateKeys = [
    "AtlasNotableActive",
    "AtlasNotableCanAllocate",
    "AtlasNotableNormal",
];
/// The frames of keystones.
const KEYSTONE_FRAME: StateKeys = [
    "AtlasKeystoneActive",
    "AtlasKeystoneCanAllocate",
    "AtlasKeystoneNormal",
];

/// The half size of the icon of each kind, in tree units: a little more than the hole of the
/// frame, so that the frame covers the edge of the icon.
const fn icon_radius(kind: NodeStyle) -> f64 {
    match kind {
        NodeStyle::Keystone => 63.0,
        NodeStyle::Notable => 44.0,
        NodeStyle::Normal | NodeStyle::Mastery | NodeStyle::Socket | NodeStyle::Start => 27.0,
    }
}

/// The sprites of the Atlas node of `input`. A start node draws the art of its tree, keyed by
/// its id in `startNode`.
pub(super) fn node_art<'a>(art: &'a TreeArt, input: &NodeArtInput<'_>) -> NodeArt<'a> {
    let node = input.node;
    let frame_radius = NodeRadii::sprites(Game::Poe2, TreeKind::Atlas).of(node.kind);
    let frames = match node.kind {
        NodeStyle::Start => {
            let key = node.id.to_string();
            return NodeArt {
                frame: art.sized_part("startNode", Some(&key), frame_radius),
                ..NodeArt::default()
            };
        }
        NodeStyle::Keystone => &KEYSTONE_FRAME,
        NodeStyle::Notable => &NOTABLE_FRAME,
        // The Atlas has no masteries or jewel sockets.
        NodeStyle::Normal | NodeStyle::Mastery | NodeStyle::Socket => &SMALL_FRAME,
    };
    let icons = if input.full_icon {
        "skills"
    } else {
        "skillsDisabled"
    };
    NodeArt {
        icon: art.sized_part(icons, node.icon.as_deref(), icon_radius(node.kind)),
        clip_icon: true,
        frame: art.sized_part("frame", Some(input.state.pick(frames)), frame_radius),
        ..NodeArt::default()
    }
}
