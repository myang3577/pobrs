//! The sprites of each node of the `PoE` 1 Atlas tree, from the categories of the Atlas art.

use super::{
    KEYSTONE_FRAME, NOTABLE_FRAME, NodeArt, NodeArtInput, NodePart, SKILL_FRAME, StateKeys,
};
use crate::art::TreeArt;
use crate::layout::{AtlasLayout, NodeStyle};

/// The art of the start node.
const START_ART: &str = "AtlasPassiveSkillScreenStart";
/// The icon of a gateway, in `wormholeActive` and `wormholeInactive`.
const GATEWAY_ICON: &str = "Wormhole";
/// The frames of gateways.
const GATEWAY_FRAME: StateKeys = [
    "WormholeFrameAllocated",
    "WormholeFrameCanAllocate",
    "WormholeFrameUnallocated",
];

/// The sprites of the Atlas node of `input`.
pub(super) fn node_art<'a>(
    art: &'a TreeArt,
    atlas: &AtlasLayout,
    input: &NodeArtInput<'_>,
) -> NodeArt<'a> {
    let node = input.node;
    if atlas.is_gateway(node.id) {
        let category = if input.allocated {
            "wormholeActive"
        } else {
            "wormholeInactive"
        };
        return framed_icon(
            art,
            art.natural_part(category, Some(GATEWAY_ICON)),
            &GATEWAY_FRAME,
            input,
        );
    }
    match node.kind {
        NodeStyle::Start => NodeArt {
            frame: art.natural_part("startNode", Some(START_ART)),
            ..NodeArt::default()
        },
        NodeStyle::Mastery => NodeArt {
            icon: art.natural_part("mastery", node.icon.as_deref()),
            ..NodeArt::default()
        },
        NodeStyle::Keystone => skill_art(
            art,
            ("keystoneActive", "keystoneInactive"),
            &KEYSTONE_FRAME,
            input,
        ),
        NodeStyle::Notable => skill_art(
            art,
            ("notableActive", "notableInactive"),
            &NOTABLE_FRAME,
            input,
        ),
        // The Atlas has no jewel sockets.
        NodeStyle::Normal | NodeStyle::Socket => {
            skill_art(art, ("normalActive", "normalInactive"), &SKILL_FRAME, input)
        }
    }
}

/// The icon of a skill from the `(active, inactive)` icon categories, in the frame of `frames`.
fn skill_art<'a>(
    art: &'a TreeArt,
    (active, inactive): (&str, &str),
    frames: &StateKeys,
    input: &NodeArtInput<'_>,
) -> NodeArt<'a> {
    let category = if input.allocated { active } else { inactive };
    let icon = art.natural_part(category, input.node.icon.as_deref());
    framed_icon(art, icon, frames, input)
}

/// `icon` clipped to a circle in the frame of `frames` for the state of `input`.
fn framed_icon<'a>(
    art: &'a TreeArt,
    icon: Option<NodePart<'a>>,
    frames: &StateKeys,
    input: &NodeArtInput<'_>,
) -> NodeArt<'a> {
    NodeArt {
        icon,
        clip_icon: true,
        frame: art.natural_part("frame", Some(input.state.pick(frames))),
        ..NodeArt::default()
    }
}
