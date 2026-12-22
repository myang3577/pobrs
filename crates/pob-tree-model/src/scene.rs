//! What a drawing of the tree shows besides the tree: the marks of the build and of the pointer.

use pob_data_gen::game_data::JewelRadiusDef;
use rustc_hash::{FxHashMap, FxHashSet};

use crate::art::TreeArt;
use crate::camera::Camera;
use crate::color::Rgba;
use crate::geometry::Size;
use crate::layout::{GraphNode, NodeStyle, TreeGraph};
use crate::overlay::{AnnotationIndex, PowerHeatmap, SocketRadius, SpecCompare, WeaponSetNodes};
use crate::path::UnconnectedNodes;

/// A set of node ids.
pub type NodeSet = FxHashSet<u32>;

/// The marks of the build on the tree. They change with the build, the search, and the power
/// report, not with the pointer.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct BuildMarks {
    /// The allocated nodes.
    pub allocated: NodeSet,
    /// The nodes of each `PoE` 2 weapon set.
    pub weapon_sets: WeaponSetNodes,
    /// The nodes that jewels let the spec allocate without a path.
    pub unconnected: UnconnectedNodes,
    /// The item and jewel annotations of the tree.
    pub annotations: AnnotationIndex,
    /// The mounted `PoE` 1 cluster jewel child sockets.
    pub cluster_sockets: NodeSet,
    /// The item text of the jewel in each socket, by socket node id. It picks the socket art.
    pub socket_jewels: FxHashMap<u32, String>,
    /// Replacement icon keys by node id (for example, the chosen option of a `PoE` 2 Atlas choice
    /// node).
    pub icon_overrides: FxHashMap<u32, String>,
    /// The radius of the jewel in each socket, in drawing order.
    pub jewel_radii: Vec<(u32, SocketRadius)>,
    /// All jewel radii of the tree data, for the radius preview of a hovered socket.
    pub radius_previews: Vec<JewelRadiusDef>,
    /// The base class of the build. It picks the `PoE` 2 class art.
    pub class_name: Option<String>,
    /// The ascendancy of the build. It picks the ascendancy art and the connector tints.
    pub ascendancy_name: Option<String>,
    /// The nodes that differ between the active spec and a compared spec.
    pub spec_compare: Option<SpecCompare>,
    /// The power heatmap. `None` when it does not show.
    pub power: Option<PowerHeatmap>,
    /// The node that a power report row focused.
    pub focused: Option<u32>,
    /// The search matches.
    pub matches: Vec<u32>,
    /// The search match that the user stepped to.
    pub current_match: Option<u32>,
}

impl BuildMarks {
    /// The heatmap color of `node`. The nodes that the spec or an item allocates, and the
    /// starts, keep their look.
    pub(crate) fn power_color(&self, node: &GraphNode) -> Option<Rgba> {
        let heatmap = self.power.as_ref()?;
        let keeps_look = node.kind == NodeStyle::Start
            || self.allocated.contains(&node.id)
            || self.annotations.anointed.contains(&node.id);
        (!keeps_look).then(|| heatmap.color(node.id))
    }
}

/// The marks of the pointer on the tree. They change on each hover.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct PointerMarks {
    /// The hovered node.
    pub hover: Option<u32>,
    /// The unallocated nodes of the previewed path, from the allocated side to the target.
    pub path: Vec<u32>,
    /// Allocated nodes that a click on the hovered node would refund.
    pub refund: NodeSet,
    /// The user traces a path with Shift. Upstream then marks no node that the hover unlocks.
    pub tracing: bool,
}

/// Everything that one drawing of the tree reads.
#[derive(Debug, Clone, Copy)]
pub struct TreeScene<'a> {
    /// The tree as the build shows it.
    pub graph: &'a TreeGraph,
    /// The art of the tree version. The tree draws plain shapes without it.
    pub art: Option<&'a TreeArt>,
    /// The camera.
    pub camera: Camera,
    /// The size of the view, in pixels.
    pub size: Size,
    /// The marks of the build.
    pub build: &'a BuildMarks,
    /// The marks of the pointer.
    pub pointer: &'a PointerMarks,
    /// The time in milliseconds that turns the ring art of socketed jewels. 0 draws them
    /// unturned, as upstream does without animations.
    pub ring_clock: f64,
}
