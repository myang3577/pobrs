//! The sprites of each node state, as upstream `PassiveTreeView.lua` picks them.

mod jewels;
mod poe1;
mod poe1_atlas;
mod poe2;
mod poe2_atlas;
#[cfg(test)]
mod tests;

use pob_core::Game;

use super::{Sprite, Tint, TreeArt};
use crate::geometry::Size;
use crate::layout::{GraphNode, NodeStyle, TreeGraph};
use crate::path::locked::is_unlocked_by_unseen_path;
use crate::scene::BuildMarks;

/// A sprite of a node and its size in tree units.
pub(crate) type NodePart<'a> = (&'a Sprite, Size);

/// The frame state of a node, as upstream: allocated (or hovered), on the path, or neither.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum FrameState {
    /// Allocated or hovered.
    Alloc,
    /// On the previewed path.
    Path,
    /// Any other node.
    Unalloc,
}

/// Upstream sprite keys by frame state: allocated, can allocate, and unallocated.
type StateKeys = [&'static str; 3];

impl FrameState {
    /// The key of the state in `keys`.
    const fn pick(self, keys: &StateKeys) -> &'static str {
        match self {
            Self::Alloc => keys[0],
            Self::Path => keys[1],
            Self::Unalloc => keys[2],
        }
    }
}

/// The frames of small passives.
const SKILL_FRAME: StateKeys = [
    "PSSkillFrameActive",
    "PSSkillFrameHighlighted",
    "PSSkillFrame",
];
/// The frames of notables.
const NOTABLE_FRAME: StateKeys = [
    "NotableFrameAllocated",
    "NotableFrameCanAllocate",
    "NotableFrameUnallocated",
];
/// The frames of keystones.
const KEYSTONE_FRAME: StateKeys = [
    "KeystoneFrameAllocated",
    "KeystoneFrameCanAllocate",
    "KeystoneFrameUnallocated",
];
/// The frames of jewel sockets.
const JEWEL_FRAME: StateKeys = [
    "JewelFrameAllocated",
    "JewelFrameCanAllocate",
    "JewelFrameUnallocated",
];

/// What the art of a node depends on.
#[derive(Debug, Clone, Copy)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "each flag is an independent mark of the build or the pointer that upstream reads"
)]
pub(crate) struct NodeArtInput<'a> {
    pub(crate) node: &'a GraphNode,
    pub(crate) allocated: bool,
    pub(crate) state: FrameState,
    /// The icon draws in full color: the node is allocated, or it has the name of the hovered
    /// node. Else a `PoE` 2 icon draws half gray.
    pub(crate) full_icon: bool,
    /// An allocated node is next to the mastery. It then shows its connected icon.
    pub(crate) connected: bool,
    /// An item anoints the node.
    pub(crate) anointed: bool,
    /// The node is a socket of a mounted `PoE` 1 cluster jewel.
    pub(crate) cluster_socket: bool,
    /// The item text of the jewel in the socket.
    pub(crate) jewel: Option<&'a str>,
    /// Replacement icon key for this node (for example, the chosen option of a choice node).
    pub(crate) icon_override: Option<&'a str>,
    /// Selected replacement ascendancy name (for example `"Abyssal Lich"` on a `"Lich"` node).
    pub(crate) ascendancy_override: Option<&'a str>,
    /// The upstream tint of the frame.
    pub(crate) frame_tint: Option<Tint>,
    /// The upstream tint of the icon.
    pub(crate) icon_tint: Option<Tint>,
}

impl<'a> NodeArtInput<'a> {
    /// The icon key of the node, preferring any chosen option's icon override.
    pub(crate) fn icon(&self) -> Option<&'a str> {
        self.icon_override.or(self.node.icon.as_deref())
    }
}

/// The sprites of a node, in drawing order. Each is absent when the manifest has no such art.
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct NodeArt<'a> {
    /// The node draws nothing as sprites, such as a `PoE` 2 class start behind the class art.
    pub(crate) hidden: bool,
    /// The art behind an allocated mastery or notable.
    pub(crate) effect: Option<NodePart<'a>>,
    pub(crate) icon: Option<NodePart<'a>>,
    /// Square skill icons are clipped to a circle. Mastery, socket, and quest art is not.
    pub(crate) clip_icon: bool,
    pub(crate) frame: Option<NodePart<'a>>,
    /// Draws the frame below the icon (`PoE` 2 quest reward discs).
    pub(crate) frame_under_icon: bool,
    /// The upstream tint of the frame.
    pub(crate) frame_tint: Option<Tint>,
    /// The upstream tint of the icon.
    pub(crate) icon_tint: Option<Tint>,
    /// The jewel in the socket, drawn above the frame.
    pub(crate) jewel: Option<NodePart<'a>>,
    /// Optional badge drawn above the icon and frame (`PoE` 2 quest variant `GoldenNumber<n>`).
    pub(crate) badge: Option<NodePart<'a>>,
}

/// The marks of the pointer that change the art of a node.
#[derive(Debug, Clone, Copy)]
struct NodePointer {
    hover: Option<u32>,
    on_path: bool,
    unseen_path_tint: bool,
}

// The draw passes cannot name the types of this private module, so the entry point takes the
// marks as plain values and returns a value whose fields they read.
impl TreeArt {
    /// The sprites of `node` of `graph` with the marks of `build` and the hovered node `hover`.
    /// `on_path` tells if the node is on the previewed path, and `unseen_path_tint` if the
    /// hovered Unseen Path draws green the frames of the nodes that it unlocks.
    pub(crate) fn node_art<'a>(
        &'a self,
        graph: &TreeGraph,
        build: &BuildMarks,
        node: &GraphNode,
        hover: Option<u32>,
        on_path: bool,
        unseen_path_tint: bool,
    ) -> NodeArt<'a> {
        let pointer = NodePointer {
            hover,
            on_path,
            unseen_path_tint,
        };
        let input = node_art_input(graph, build, node, pointer);
        let atlas_art = match (graph.atlas(), self.game) {
            (None, _) => return self.pick_node_art(&input),
            (Some(layout), Game::Poe1) => poe1_atlas::node_art(self, layout, &input),
            (Some(_), Game::Poe2) => poe2_atlas::node_art(self, &input),
        };
        NodeArt {
            frame_tint: input.frame_tint,
            icon_tint: input.icon_tint,
            ..atlas_art
        }
    }

    /// The sprites of a compare-only node: drawn allocated and tinted green
    /// (`PassiveTreeView.lua:1127-1166`).
    pub(crate) fn compare_only_node_art(&self, node: &GraphNode) -> NodeArt<'_> {
        self.pick_node_art(&NodeArtInput {
            node,
            allocated: true,
            state: FrameState::Alloc,
            full_icon: true,
            connected: false,
            anointed: false,
            cluster_socket: node.kind == NodeStyle::Socket,
            jewel: None,
            icon_override: None,
            ascendancy_override: None,
            frame_tint: Some(Tint::BrightGreen),
            icon_tint: Some(Tint::BrightGreen),
        })
    }

    /// The sprites of the node of `input` for the game of the art.
    fn pick_node_art(&self, input: &NodeArtInput<'_>) -> NodeArt<'_> {
        let art = match self.game {
            Game::Poe1 => poe1::node_art(self, input),
            Game::Poe2 => poe2::node_art(self, input),
        };
        NodeArt {
            frame_tint: input.frame_tint,
            icon_tint: input.icon_tint,
            ..art
        }
    }

    /// The sprite `key` of `category` at its own size, when the manifest has it.
    fn natural_part(&self, category: &str, key: Option<&str>) -> Option<NodePart<'_>> {
        let sprite = self.sprite(category, key?)?;
        Some((sprite, sprite.tree_size(self.game, None)))
    }

    /// The sprite `key` of `category` drawn `radius` tree units around its center, as the
    /// upstream `PoE` 2 target sizes.
    fn sized_part(&self, category: &str, key: Option<&str>, radius: f64) -> Option<NodePart<'_>> {
        let sprite = self.sprite(category, key?)?;
        Some((sprite, sprite.tree_size(self.game, Some(radius))))
    }
}

/// The art input of `node`, as upstream derives the state of a node in `PassiveTreeView.lua`.
fn node_art_input<'a>(
    graph: &TreeGraph,
    build: &'a BuildMarks,
    node: &'a GraphNode,
    pointer: NodePointer,
) -> NodeArtInput<'a> {
    let id = node.id;
    let allocated = build.allocated.contains(&id);
    // Upstream draws a hovered node with its allocated frame, and path nodes as can-allocate. The
    // power heatmap shows each node allocated, so that its color is clear.
    let heatmap = build.power.is_some();
    let power_tint = build.power_color(node).map(Tint::Recolor);
    let state = if allocated || heatmap || pointer.hover == Some(id) {
        FrameState::Alloc
    } else if pointer.on_path {
        FrameState::Path
    } else {
        FrameState::Unalloc
    };
    // Upstream draws the icons of every node with the name of the hovered node in full color.
    let has_hovered_name = || {
        pointer
            .hover
            .and_then(|hover| graph.node(hover))
            .is_some_and(|hovered| hovered.name == node.name)
    };
    let connected = node.kind == NodeStyle::Mastery
        && !allocated
        && graph
            .neighbors(id)
            .any(|other| build.allocated.contains(&other));
    let ascendancy_override = build.ascendancy_name.as_deref().filter(|&selected| {
        node.ascendancy_name.as_deref().is_some_and(|node_asc| {
            node_asc != selected
                && graph
                    .ascendancies()
                    .iter()
                    .any(|asc| asc.name == selected && asc.node_name == node_asc)
        })
    });
    NodeArtInput {
        node,
        allocated,
        state,
        full_icon: allocated || heatmap || has_hovered_name(),
        connected,
        anointed: build.annotations.anointed.contains(&id),
        cluster_socket: build.cluster_sockets.contains(&id),
        jewel: build.socket_jewels.get(&id).map(String::as_str),
        icon_override: build.icon_overrides.get(&id).map(String::as_str),
        ascendancy_override,
        frame_tint: power_tint.or_else(|| {
            (pointer.unseen_path_tint && is_unlocked_by_unseen_path(node))
                .then_some(Tint::BrightGreen)
        }),
        icon_tint: power_tint,
    }
}
