//! The `PoE` 2 sprites of each node, as upstream `PassiveTreeView.lua` picks them.
//!
//! Upstream draws the icon of a node that is not allocated, and not named as the hovered node,
//! half gray. The export writes these half-gray copies to their own sheets (`skillsDisabled`,
//! `frameDisabled`), so a half-gray icon is a sprite of its own and not a tint.

use pob_data_gen::tree::NodeOverlay;

use super::jewels::poe2_jewel_socket;
use super::{
    FrameState, JEWEL_FRAME, KEYSTONE_FRAME, NOTABLE_FRAME, NodeArt, NodeArtInput, NodePart,
    SKILL_FRAME,
};
use crate::art::TreeArt;
use crate::layout::{GraphNode, NodeStyle};

/// Upstream `GetNodeTargetSize`: the icon and frame half sizes, in tree units.
#[derive(Debug, Clone, Copy)]
struct TargetSize {
    icon: f64,
    frame: f64,
}

impl TargetSize {
    const fn new(icon: f64, frame: f64) -> Self {
        Self { icon, frame }
    }
}

/// Half size of the art behind an allocated notable or mastery.
const EFFECT_RADIUS: f64 = 380.0;
/// Half size of the `GoldenNumber<n>` badge on an allocated quest variant node
/// (`PassiveTree.lua:857`).
const QUEST_NUMBER_RADIUS: f64 = 46.0;

/// The target size of the node.
fn target_size(node: &GraphNode) -> TargetSize {
    if node.contain_jewel_socket {
        // A notable that holds a jewel draws as a socket.
        return TargetSize::new(80.0, 80.0);
    }
    if node.quest_reward {
        return TargetSize::new(72.0, 80.0);
    }
    let ascendancy = node.ascendancy_name.is_some();
    match node.kind {
        NodeStyle::Normal if ascendancy => TargetSize::new(37.0, 80.0),
        NodeStyle::Notable if ascendancy => TargetSize::new(54.0, 100.0),
        NodeStyle::Keystone => TargetSize::new(82.0, 120.0),
        NodeStyle::Mastery | NodeStyle::Notable => TargetSize::new(54.0, 80.0),
        NodeStyle::Normal => TargetSize::new(37.0, 54.0),
        NodeStyle::Socket => TargetSize::new(76.0, 76.0),
        NodeStyle::Start => TargetSize::new(37.0, 50.0),
    }
}

/// The frame of `overlay` in `state`.
fn overlay_key(overlay: &NodeOverlay, state: FrameState) -> &str {
    match state {
        FrameState::Alloc => &overlay.alloc,
        FrameState::Path => &overlay.path,
        FrameState::Unalloc => &overlay.unalloc,
    }
}

/// The frame of the node: the frame of the node itself, such as an ascendancy or Oracle frame,
/// else the frame of its kind. Class starts have no frame, and ascendancy starts show the
/// middle emblem.
fn frame_key(node: &GraphNode, state: FrameState) -> Option<&str> {
    if node.kind == NodeStyle::Start {
        return node.ascendancy_name.as_ref().map(|_| "AscendancyMiddle");
    }
    if let Some(overlay) = &node.node_overlay {
        return Some(overlay_key(overlay, state));
    }
    let keys = match node.kind {
        NodeStyle::Keystone => &KEYSTONE_FRAME,
        NodeStyle::Normal => &SKILL_FRAME,
        NodeStyle::Notable => &NOTABLE_FRAME,
        NodeStyle::Socket => &JEWEL_FRAME,
        NodeStyle::Mastery | NodeStyle::Start => return None,
    };
    Some(state.pick(keys))
}

/// The sheet of the frame: `frame`, or its half-gray copy. Upstream draws the emblem of an
/// unallocated ascendancy start half gray, and the frame of a notable that holds a jewel as
/// its icon (`shouldFadeOut`).
fn frame_category(input: &NodeArtInput<'_>) -> &'static str {
    let node = input.node;
    let faded = (node.kind == NodeStyle::Start && !input.allocated)
        || (node.contain_jewel_socket && !input.full_icon);
    if faded { "frameDisabled" } else { "frame" }
}

/// Upstream draws a socket, or a notable that holds a jewel, as its frame without an icon.
fn is_socket_art(node: &GraphNode) -> bool {
    node.kind == NodeStyle::Socket || node.contain_jewel_socket
}

fn icon<'a>(art: &'a TreeArt, input: &NodeArtInput<'_>) -> Option<NodePart<'a>> {
    let node = input.node;
    if is_socket_art(node) || node.kind == NodeStyle::Start {
        return None;
    }
    let category = if input.full_icon {
        "skills"
    } else {
        "skillsDisabled"
    };
    art.sized_part(category, node.icon.as_deref(), target_size(node).icon)
}

/// The art of the jewel in an allocated socket, above its frame.
fn jewel<'a>(art: &'a TreeArt, input: &NodeArtInput<'_>) -> Option<NodePart<'a>> {
    let node = input.node;
    let text = input
        .jewel
        .filter(|_| is_socket_art(node) && input.allocated)?;
    let key = poe2_jewel_socket(art, text);
    art.sized_part("jewelSockets", key, target_size(node).frame)
}

/// The frame sprite of `input`, resolving replacement ascendancy frames (such as `Abyssal Lich`
/// replacing `Lich`) when available in `art`: the jewel socket frame of the replacing
/// ascendancy, else the frame named after it.
fn frame<'a>(art: &'a TreeArt, input: &NodeArtInput<'_>) -> Option<NodePart<'a>> {
    let node = input.node;
    let category = frame_category(input);
    let radius = target_size(node).frame;
    if let Some(overlay) = input
        .ascendancy_override
        .and_then(|selected| node.replacement_overlays.get(selected))
    {
        return art.sized_part(category, Some(overlay_key(overlay, input.state)), radius);
    }
    let key = frame_key(node, input.state)?;
    if let (Some(selected), Some(base_asc)) =
        (input.ascendancy_override, node.ascendancy_name.as_deref())
        && let Some(suffix) = key.strip_prefix(base_asc)
    {
        let swapped = format!("{selected}{suffix}");
        if let Some(part) = art.sized_part(category, Some(&swapped), radius) {
            return Some(part);
        }
    }
    art.sized_part(category, Some(key), radius)
}

/// The `GoldenNumber<variantIndex>` marker on an allocated quest reward variant node
/// (`PassiveTreeView.lua:1199-1207`).
fn quest_badge<'a>(art: &'a TreeArt, input: &NodeArtInput<'_>) -> Option<NodePart<'a>> {
    let node = input.node;
    if !node.quest_reward || !input.allocated {
        return None;
    }
    let index = node.variant_index?;
    let key = format!("GoldenNumber{index}");
    art.sized_part("frame", Some(&key), QUEST_NUMBER_RADIUS)
}

/// The sprites of a node of `input`.
pub(super) fn node_art<'a>(art: &'a TreeArt, input: &NodeArtInput<'_>) -> NodeArt<'a> {
    let node = input.node;
    if node.is_class_start() {
        return NodeArt {
            hidden: true,
            ..NodeArt::default()
        };
    }
    let effect = node
        .active_effect_image
        .as_deref()
        .filter(|_| input.allocated);
    NodeArt {
        hidden: false,
        effect: art.sized_part("masteryActiveEffect", effect, EFFECT_RADIUS),
        icon: icon(art, input),
        clip_icon: !node.quest_reward && node.kind != NodeStyle::Mastery && !is_socket_art(node),
        frame: frame(art, input),
        frame_under_icon: node.quest_reward,
        frame_tint: None,
        icon_tint: None,
        jewel: jewel(art, input),
        badge: quest_badge(art, input),
    }
}
