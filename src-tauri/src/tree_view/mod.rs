//! The passive tree graph of the UI canvas: the positioned graph of `pob-tree-model` with the
//! node views of `pob-workbench`.

mod ascendancies;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod viewport_tests;

use pob_app::{GameBundle, jewel_radii};
use pob_core::Game;
use pob_data_gen::game_data::JewelRadiusDef;
use pob_data_gen::tree::PassiveTreeData;
use pob_tree_model::layout::{ClassBackground, Edge, GroupBackground, ImageNode, TreeGraph};
use pob_workbench::WorkbenchError;
use pob_workbench::views::tree::nodes::{AttributeOptionView, TreeNodeView};
use pob_workbench::views::tree::{TattooView, TreeNodeViews, tree_node_views};
use serde::Serialize;
use tauri::State;

use self::ascendancies::AscendancyView;
use crate::{Workbench, run_blocking};

/// Decorative background art drawn behind a passive tree group (`PoE` 1).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct TreeGroupBackgroundView {
    /// World-space X coordinate of the group centre.
    pub x: f64,
    /// World-space Y coordinate of the group centre.
    pub y: f64,
    /// Upstream background image key (for example `PSGroupBackground3`).
    pub image: String,
    /// True when the sprite represents half of a symmetric background that is mirrored.
    pub is_half_image: bool,
}

impl From<&GroupBackground> for TreeGroupBackgroundView {
    fn from(background: &GroupBackground) -> Self {
        Self {
            x: background.center.x,
            y: background.center.y,
            image: background.image.clone(),
            is_half_image: background.is_half_image,
        }
    }
}

/// Positioned background art for a base class or ascendancy (`PoE` 2).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct TreeClassBackgroundView {
    /// Base class display name.
    pub class_name: String,
    /// Ascendancy display name, or `None` for a base class background.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ascendancy_name: Option<String>,
    /// World-space X coordinate on the tree canvas.
    pub x: f64,
    /// World-space Y coordinate on the tree canvas.
    pub y: f64,
    /// World-space width on the tree canvas.
    pub width: f64,
    /// World-space height on the tree canvas.
    pub height: f64,
    /// Upstream sprite identifier (for example `ClassesStormweaver`).
    pub image: String,
}

impl From<&ClassBackground> for TreeClassBackgroundView {
    fn from(background: &ClassBackground) -> Self {
        Self {
            class_name: background.class_name.clone(),
            ascendancy_name: background.ascendancy_name.clone(),
            x: background.center.x,
            y: background.center.y,
            width: background.size.width,
            height: background.size.height,
            image: background.image.clone(),
        }
    }
}

/// The art of an image-only node (`PoE` 2), at its position on the tree.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct TreeImageNodeView {
    /// World-space X coordinate on the tree canvas.
    pub x: f64,
    /// World-space Y coordinate on the tree canvas.
    pub y: f64,
    /// Upstream sprite key of the art.
    pub image: String,
    /// Nodes that must all be allocated before the art shows. Empty when it always shows.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub unlock_nodes: Vec<u32>,
}

impl From<&ImageNode> for TreeImageNodeView {
    fn from(node: &ImageNode) -> Self {
        Self {
            x: node.position.x,
            y: node.position.y,
            image: node.image.clone(),
            unlock_nodes: node.unlock_nodes.clone(),
        }
    }
}

/// A circular arc that draws an edge between two nodes of the same group and orbit. The arc
/// follows the orbit circle, around the group centre, instead of the straight chord.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct TreeArcView {
    /// Lower node id of the edge.
    pub from: u32,
    /// Higher node id of the edge.
    pub to: u32,
    /// X coordinate of the group centre in tree units.
    pub x: f64,
    /// Y coordinate of the group centre in tree units.
    pub y: f64,
    /// Orbit radius in tree units.
    pub radius: f64,
}

impl TreeArcView {
    fn of(edge: &Edge) -> Option<Self> {
        let arc = edge.arc?;
        Some(Self {
            from: edge.from,
            to: edge.to,
            x: arc.center.x,
            y: arc.center.y,
            radius: arc.radius,
        })
    }
}

/// Passive tree graph.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct TreeGraphView {
    /// Tree version, for example `3_30`.
    pub version: String,
    /// Nodes that have a position.
    pub nodes: Vec<TreeNodeView>,
    /// Edges as `[from_id, to_id]`. Each pair appears once.
    pub edges: Vec<[u32; 2]>,
    /// Edges that draw as orbit arcs. Each one matches an entry of `edges`.
    pub arcs: Vec<TreeArcView>,
    /// Decorative group backgrounds (`PoE` 1). Empty when absent.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub group_backgrounds: Vec<TreeGroupBackgroundView>,
    /// Positioned class and ascendancy backgrounds (`PoE` 2). Empty when absent.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub class_backgrounds: Vec<TreeClassBackgroundView>,
    /// The art of the image-only nodes (`PoE` 2). Empty when absent.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub image_nodes: Vec<TreeImageNodeView>,
    /// Ascendancies and bloodlines that the user can select.
    pub ascendancies: Vec<AscendancyView>,
    /// The different lists of tattoos and runegrafts that nodes accept (`PoE` 1).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tattoo_groups: Vec<Vec<TattooView>>,
    /// All jewel radii, in upstream `data.jewelRadii` order and tree units: the fixed radii, the
    /// `Variable` rings, and the `PoE` 2 increased radii, with their preview colors.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub jewel_radii: Vec<JewelRadiusDef>,
    /// The options of the attribute nodes, in upstream order (`PoE` 2).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub attribute_options: Vec<AttributeOptionView>,
}

/// The graph of `tree` with the node views of `bundle`.
fn tree_graph_view(tree: &PassiveTreeData, bundle: &GameBundle) -> TreeGraphView {
    let graph = TreeGraph::from_tree(tree);
    let shown = graph.nodes().iter().map(|node| {
        let at = node.position;
        (node.id, (at.x, at.y))
    });
    let TreeNodeViews {
        nodes,
        tattoo_groups,
        attribute_options,
    } = tree_node_views(tree, bundle, shown);
    TreeGraphView {
        version: graph.version().to_owned(),
        nodes,
        edges: graph
            .edges()
            .iter()
            .map(|edge| [edge.from, edge.to])
            .collect(),
        arcs: graph.edges().iter().filter_map(TreeArcView::of).collect(),
        group_backgrounds: graph.group_backgrounds().iter().map(Into::into).collect(),
        class_backgrounds: graph.class_backgrounds().iter().map(Into::into).collect(),
        image_nodes: graph.image_nodes().iter().map(Into::into).collect(),
        ascendancies: graph.ascendancies().iter().map(Into::into).collect(),
        tattoo_groups,
        jewel_radii: jewel_radii(bundle),
        attribute_options,
    }
}

fn tree_viewport_data(
    workbench: &Workbench,
    game: Game,
) -> Result<Option<TreeGraphView>, WorkbenchError> {
    workbench.with_game_tree(game, |bundle, tree| tree_graph_view(tree, bundle))
}

#[tauri::command]
pub(crate) async fn get_tree_viewport_data(
    game: Game,
    state: State<'_, Workbench>,
) -> Result<Option<TreeGraphView>, String> {
    run_blocking(state, move |desktop| tree_viewport_data(desktop, game)).await
}
