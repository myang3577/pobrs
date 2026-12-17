//! The tree of the active game and the marks of the build on it, read from the workbench.

use std::sync::Arc;

use pob_core::Game;
use pob_data_gen::game_data::JewelRadiusDef;
use pob_tree_model::art::{ImageId, TreeArt};
use pob_tree_model::geometry::{Point, Size};
use pob_tree_model::layout::{ClusterGraph, GraphNode, NodeKind, NodeOverride, TreeGraph};
use pob_tree_model::overlay::{AnnotationIndex, FixedJewelRadii, WeaponSetNodes, socket_radii};
use pob_tree_model::scene::{BuildMarks, NodeSet};
use pob_workbench::views::tree::nodes::{TreeNodeKind, TreeNodeView};
use pob_workbench::views::tree::{TreeNodeViews, tree_node_views};
use pob_workbench::{BuildView, Workbench, WorkbenchError};
use rustc_hash::FxHashMap;

use super::raster::ArtPixmaps;

/// The tree of one game and version, its art, and the text of its nodes.
#[derive(Debug)]
pub(crate) struct TreeData {
    pub(crate) game: Game,
    /// The graph of the tree data, before the build adds cluster jewels and choices.
    pub(crate) graph: Arc<TreeGraph>,
    /// The tooltip views of the nodes, by node id.
    pub(crate) nodes: FxHashMap<u32, TreeNodeView>,
    /// The art. `None` when the export has no art of the version.
    pub(crate) art: Option<Arc<TreeArt>>,
    /// The decoded images of the art.
    pub(crate) pixmaps: Arc<ArtPixmaps>,
    /// All jewel radii of the game data.
    pub(crate) radii: Vec<JewelRadiusDef>,
}

impl TreeData {
    /// Reads the tree of the active build of `game`, decodes its art, and indexes its nodes.
    /// `None` without game data. An image that fails to decode stays out, so its art draws as
    /// a plain shape.
    ///
    /// # Errors
    ///
    /// Returns an error if the session is unavailable or the tree version is missing.
    pub(crate) fn load(workbench: &Workbench, game: Game) -> Result<Option<Self>, WorkbenchError> {
        let read = workbench.with_game_tree(game, |bundle, tree| {
            let graph = TreeGraph::from_tree(tree);
            let shown = graph
                .nodes()
                .iter()
                .map(|node| (node.id, (node.position.x, node.position.y)));
            let TreeNodeViews { nodes, .. } = tree_node_views(tree, bundle, shown);
            (graph, nodes, pob_app::jewel_radii(bundle))
        })?;
        let Some((graph, nodes, radii)) = read else {
            return Ok(None);
        };
        let manifest = workbench.game_asset_manifest(game)?;
        let mut art = manifest.and_then(|manifest| TreeArt::new(&manifest, graph.version()));
        let pixmaps = art
            .as_mut()
            .map_or_else(ArtPixmaps::default, |art| art_pixmaps(workbench, art));
        Ok(Some(Self {
            game,
            graph: Arc::new(graph),
            nodes: nodes.into_iter().map(|node| (node.id, node)).collect(),
            art: art.map(Arc::new),
            pixmaps: Arc::new(pixmaps),
            radii,
        }))
    }
}

/// The pixmaps of the images of `art`, which decode on first use. The images whose size
/// reads are marked as loaded; the others stay out of the draw lists, or draw as plain shapes.
fn art_pixmaps(workbench: &Workbench, art: &mut TreeArt) -> ArtPixmaps {
    let game = art.game();
    let paths: Vec<(ImageId, String)> = art
        .images()
        .map(|(id, path)| (id, path.to_owned()))
        .collect();
    for (id, path) in &paths {
        let size = workbench
            .resolve_asset(game, path)
            .ok()
            .and_then(|file| image::image_dimensions(file).ok());
        if let Some((width, height)) = size.filter(|&(width, height)| width > 0 && height > 0) {
            art.set_loaded(*id, Size::new(f64::from(width), f64::from(height)));
        }
    }
    let workbench = workbench.clone();
    let count = paths.len();
    ArtPixmaps::new(count, move |id| {
        let (_, path) = paths.get(id.index())?;
        workbench.decode_sprite_sheet(game, path).ok()
    })
}

/// The tree as the build shows it and the marks of the build.
#[derive(Debug, Clone)]
pub(crate) struct BuildTree {
    /// The graph with the cluster jewels and the choices of the build.
    pub(crate) graph: Arc<TreeGraph>,
    /// The marks of the build.
    pub(crate) marks: Arc<BuildMarks>,
    /// The tooltip views of the mounted cluster jewel nodes, by node id.
    pub(crate) cluster_nodes: FxHashMap<u32, TreeNodeView>,
}

fn node_kind(kind: TreeNodeKind) -> NodeKind {
    match kind {
        TreeNodeKind::Normal => NodeKind::Normal,
        TreeNodeKind::Notable => NodeKind::Notable,
        TreeNodeKind::Keystone => NodeKind::Keystone,
        TreeNodeKind::Mastery => NodeKind::Mastery,
        TreeNodeKind::Socket => NodeKind::Socket,
        TreeNodeKind::Start => NodeKind::Start,
    }
}

/// The graph node of a mounted cluster jewel node.
fn cluster_node(view: &TreeNodeView) -> GraphNode {
    GraphNode {
        name: view.name.clone(),
        ascendancy_name: view.ascendancy_name.clone(),
        stats: view.stats.clone(),
        icon: view.icon.clone(),
        inactive_icon: view.inactive_icon.clone(),
        active_icon: view.active_icon.clone(),
        active_effect_image: view.active_effect_image.clone(),
        node_overlay: view.node_overlay.clone(),
        connection_art: view.connection_art.clone(),
        ..GraphNode::new(view.id, node_kind(view.kind), Point::new(view.x, view.y))
    }
}

impl BuildTree {
    /// The tree of `data` as `build` shows it. Without a build of the game of the tree, the
    /// tree shows without marks.
    pub(crate) fn new(data: &TreeData, build: Option<&BuildView>) -> Self {
        let Some(build) = build.filter(|build| build.game == data.game) else {
            return Self {
                graph: Arc::clone(&data.graph),
                marks: Arc::default(),
                cluster_nodes: FxHashMap::default(),
            };
        };
        let allocated: NodeSet = build.allocated_nodes.iter().copied().collect();
        let cluster = ClusterGraph {
            nodes: build.cluster_graph.nodes.iter().map(cluster_node).collect(),
            edges: build
                .cluster_graph
                .edges
                .iter()
                .map(|&[from, to]| (from, to))
                .collect(),
        };
        let choices: Vec<NodeOverride> = build
            .node_overrides
            .iter()
            .map(|view| NodeOverride {
                node_id: view.node_id,
                name: view.name.clone(),
                icon: view.icon.clone(),
                active_effect_image: view.active_effect_image.clone(),
                stats: view.stats.clone(),
                variant_effect_id: view.variant_effect_id,
            })
            .collect();
        let graph = data
            .graph
            .with_cluster(&cluster)
            .with_choices(&allocated, &choices);
        let marks = build_marks(data, build, allocated, &cluster);
        Self {
            graph: Arc::new(graph),
            marks: Arc::new(marks),
            cluster_nodes: build
                .cluster_graph
                .nodes
                .iter()
                .map(|node| (node.id, node.clone()))
                .collect(),
        }
    }
}

fn build_marks(
    data: &TreeData,
    build: &BuildView,
    allocated: NodeSet,
    cluster: &ClusterGraph,
) -> BuildMarks {
    let cluster_sockets = cluster.socket_ids();
    let items: FxHashMap<u32, &str> = build
        .jewel_items
        .iter()
        .map(|item| (item.id, item.raw.as_str()))
        .collect();
    let socket_jewels: FxHashMap<u32, String> = build
        .jewel_sockets
        .iter()
        .filter_map(|socket| {
            let text = items.get(&socket.item_id?)?;
            Some((socket.node_id, (*text).to_owned()))
        })
        .collect();
    // The engine rings only describe a build that it evaluated.
    let annotations = build.evaluated.then_some(&build.tree_annotations);
    let fixed = FixedJewelRadii::new(data.game, Some(&data.radii));
    let jewels = build.jewel_sockets.iter().filter_map(|socket| {
        let text = items.get(&socket.item_id?)?;
        Some((socket.node_id, *text))
    });
    let jewel_radii = socket_radii(
        data.game,
        jewels,
        &cluster_sockets,
        &fixed,
        annotations.map(|annotations| annotations.jewel_radii.as_slice()),
    );
    let [first, second, third] = &build.weapon_set_nodes;
    let set = |nodes: &Vec<u32>| nodes.iter().copied().collect();
    BuildMarks {
        allocated,
        weapon_sets: WeaponSetNodes {
            first: set(first),
            second: set(second),
            third: set(third),
        },
        annotations: annotations.map_or_else(AnnotationIndex::default, AnnotationIndex::new),
        cluster_sockets,
        socket_jewels,
        jewel_radii,
        radius_previews: data.radii.clone(),
        class_name: build.class_name.clone(),
        ascendancy_name: build.ascend_class_name.clone(),
        ..BuildMarks::default()
    }
}
