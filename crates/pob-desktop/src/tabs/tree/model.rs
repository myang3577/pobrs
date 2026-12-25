//! The tree of the active game and the marks of the build on it, read from the session.

use std::sync::Arc;

use pob_build::ClassPick;
use pob_core::Game;
use pob_data_gen::game_data::JewelRadiusDef;
use pob_data_gen::tree::PassiveTreeData;
use pob_session::views::override_views::NodeOverrideView;
use pob_session::views::tree::nodes::{AttributeOptionView, TreeNodeView};
pub(crate) use pob_session::views::tree::paths::cluster_node;
use pob_session::views::tree::paths::{BuildPaths, PathSources};
use pob_session::views::tree::{TattooView, TreeNodeViews, tree_node_views};
use pob_session::{BuildSession, BuildView, SessionError};
use pob_tree_model::art::TreeArt;
use pob_tree_model::layout::{ClusterGraph, TreeGraph};
use pob_tree_model::overlay::{
    AnnotationIndex, FixedJewelRadii, PowerHeatmap, SpecCompare, socket_radii,
};
use pob_tree_model::path::PathFinder;
use pob_tree_model::scene::BuildMarks;
use rustc_hash::FxHashMap;

use super::raster::ArtPixmaps;
use super::raster::art_cache::{TreeArtCache, VersionArt};

/// Ascendancy or bloodline entry from the passive tree, used when clicking an ascendancy node.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct TreeAscendancyInfo {
    /// `node.ascendancy_name` that nodes of this ascendancy carry.
    pub(crate) node_name: String,
    /// Class or bloodline identity.
    pub(crate) kind: TreeAscendancyKind,
}

/// Class ascendancy vs `PoE` 1 bloodline.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum TreeAscendancyKind {
    /// Class ascendancy.
    Class {
        /// The class and the ascendancy.
        class: ClassPick,
        /// Display name of the class.
        class_name: String,
    },
    /// `PoE` 1 secondary ascendancy (bloodline) with its numeric ID.
    Bloodline { id: u32 },
}

pub(super) fn tree_ascendancies(tree: &PassiveTreeData) -> Vec<TreeAscendancyInfo> {
    let classes = tree.classes.iter().flat_map(|class| {
        (1..)
            .zip(&class.ascendancies)
            .map(|(ascend_class_id, asc)| TreeAscendancyInfo {
                node_name: asc
                    .node_ascendancy
                    .clone()
                    .unwrap_or_else(|| asc.id.clone()),
                kind: TreeAscendancyKind::Class {
                    class: ClassPick {
                        class_id: class.id,
                        ascend_class_id,
                    },
                    class_name: class.name.clone(),
                },
            })
    });
    let bloodlines = tree
        .alternate_ascendancies
        .iter()
        .map(|asc| TreeAscendancyInfo {
            node_name: asc.upstream_id.clone(),
            kind: TreeAscendancyKind::Bloodline { id: asc.id },
        });
    classes.chain(bloodlines).collect()
}

/// The tree of one game and version, its art, and the text of its nodes.
#[derive(Debug)]
pub(crate) struct TreeData {
    pub(crate) game: Game,
    /// The graph of the tree data, before the build adds cluster jewels and choices.
    pub(crate) graph: Arc<TreeGraph>,
    /// The tooltip views of the nodes, by node id.
    pub(crate) nodes: FxHashMap<u32, TreeNodeView>,
    /// Tattoo and runegraft option groups referenced by `NodeChoice::Tattoo`.
    pub(crate) tattoo_groups: Vec<Vec<TattooView>>,
    /// Attribute node options in upstream order (`PoE` 2).
    pub(crate) attribute_options: Vec<AttributeOptionView>,
    /// Ascendancy and bloodline entries for tree node clicks.
    pub(crate) ascendancies: Vec<TreeAscendancyInfo>,
    /// The art. `None` when the export has no art of the version.
    pub(crate) art: Option<Arc<TreeArt>>,
    /// The decoded images of the art.
    pub(crate) pixmaps: Arc<ArtPixmaps>,
    /// All jewel radii of the game data on the tree.
    pub(crate) radii: Vec<JewelRadiusDef>,
}

impl TreeData {
    /// Reads the tree of the active build of `game` and its art from `art_cache`, and indexes
    /// its nodes. `None` without game data.
    ///
    /// # Errors
    ///
    /// Returns an error if the session is unavailable or the tree version is missing.
    pub(crate) fn load(
        session: &BuildSession,
        game: Game,
        art_cache: &TreeArtCache,
    ) -> Result<Option<Self>, SessionError> {
        let read = session.with_game_tree(game, |bundle, tree| {
            let graph = TreeGraph::from_tree(tree);
            let shown = graph
                .nodes()
                .iter()
                .map(|node| (node.id, (node.position.x, node.position.y)));
            let views = tree_node_views(tree, bundle, shown);
            let ascendancies = tree_ascendancies(tree);
            (
                graph,
                views,
                ascendancies,
                pob_build::jewel_radii(bundle, tree),
            )
        })?;
        let Some((graph, views, ascendancies, radii)) = read else {
            return Ok(None);
        };
        let TreeNodeViews {
            nodes,
            tattoo_groups,
            attribute_options,
        } = views;
        let VersionArt { art, pixmaps } = art_cache.art(session.assets(), game, graph.version())?;
        Ok(Some(Self {
            game,
            graph: Arc::new(graph),
            nodes: nodes.into_iter().map(|node| (node.id, node)).collect(),
            tattoo_groups,
            attribute_options,
            ascendancies,
            art,
            pixmaps,
            radii,
        }))
    }
}

/// Overlay marks supplied by interactive tools (search, spec compare, power heatmap, report focus).
#[derive(Debug, Clone, Default)]
pub(crate) struct OverlayMarks {
    pub(crate) spec_compare: Option<SpecCompare>,
    pub(crate) compare_only_nodes: FxHashMap<u32, TreeNodeView>,
    pub(crate) power: Option<PowerHeatmap>,
    pub(crate) focused: Option<u32>,
    pub(crate) matches: Vec<u32>,
    pub(crate) current_match: Option<u32>,
}

/// The tree as the build shows it and the marks of the build.
#[derive(Debug, Clone)]
pub(crate) struct BuildTree {
    /// The graph with the cluster jewels and the choices of the build.
    pub(crate) graph: Arc<TreeGraph>,
    /// The marks of the build (without transient tool overlays).
    base_marks: BuildMarks,
    /// The combined marks of the build and active tool overlays.
    pub(crate) marks: Arc<BuildMarks>,
    /// The tooltip views of the mounted cluster jewel nodes, by node id.
    pub(crate) cluster_nodes: FxHashMap<u32, TreeNodeView>,
    /// The tooltip views of compare-only nodes outside the active graph, by node id.
    pub(crate) compare_only_nodes: FxHashMap<u32, TreeNodeView>,
    /// Active node overrides (tattoos, runegrafts, attributes, variants) by node id.
    pub(crate) overrides: FxHashMap<u32, NodeOverrideView>,
}

impl BuildTree {
    /// The tree of `data` as `build` shows it. Without a build of the game of the tree, the
    /// tree shows without marks.
    pub(crate) fn new(data: &TreeData, build: Option<&BuildView>) -> Self {
        let Some(build) = build.filter(|build| build.game == data.game) else {
            return Self {
                graph: Arc::clone(&data.graph),
                base_marks: BuildMarks::default(),
                marks: Arc::default(),
                cluster_nodes: FxHashMap::default(),
                compare_only_nodes: FxHashMap::default(),
                overrides: FxHashMap::default(),
            };
        };
        let paths = BuildPaths::new(&data.graph, &PathSources::of(build));
        let base_marks = BuildMarks {
            allocated: paths.allocated,
            weapon_sets: paths.weapon_sets,
            unconnected: paths.unconnected,
            ..build_marks(data, build, &paths.cluster)
        };
        let overrides = build
            .node_overrides
            .iter()
            .map(|ov| (ov.node_id, ov.clone()))
            .collect();
        Self {
            graph: Arc::new(paths.graph),
            marks: Arc::new(base_marks.clone()),
            base_marks,
            cluster_nodes: build
                .cluster_graph
                .nodes
                .iter()
                .map(|node| (node.id, node.clone()))
                .collect(),
            compare_only_nodes: FxHashMap::default(),
            overrides,
        }
    }

    /// Finds the paths of the tree as the build allocates it.
    pub(crate) fn finder(&self) -> PathFinder<'_> {
        PathFinder::new(
            &self.graph,
            &self.marks.allocated,
            &self.marks.weapon_sets,
            &self.marks.unconnected,
        )
    }

    /// Recomputes `self.marks` from `self.base_marks` plus the active `overlay` tool marks.
    /// Returns `true` if `marks` changed.
    pub(crate) fn apply_overlay(&mut self, overlay: &OverlayMarks) -> bool {
        self.compare_only_nodes
            .clone_from(&overlay.compare_only_nodes);
        let mut next = self.base_marks.clone();
        next.spec_compare.clone_from(&overlay.spec_compare);
        next.power.clone_from(&overlay.power);
        next.focused = overlay.focused;
        next.matches.clone_from(&overlay.matches);
        next.current_match = overlay.current_match;
        if *self.marks == next {
            return false;
        }
        self.marks = Arc::new(next);
        true
    }

    /// Returns the effective [`TreeNodeView`] for `id` (with tattoo/attribute/variant override
    /// applied) and a `replaced` flag indicating whether an override replaced the node.
    pub(crate) fn effective_node(&self, data: &TreeData, id: u32) -> Option<(TreeNodeView, bool)> {
        let base = data
            .nodes
            .get(&id)
            .or_else(|| self.cluster_nodes.get(&id))?;
        let Some(ov) = self.overrides.get(&id) else {
            return Some((base.clone(), false));
        };
        let mut node = base.clone();
        node.name.clone_from(&ov.name);
        node.stats.clone_from(&ov.stats);
        node.unsupported_lines.clear();
        if ov.icon.is_some() {
            node.icon.clone_from(&ov.icon);
            node.active_icon.clone_from(&ov.icon);
            node.inactive_icon.clone_from(&ov.icon);
        }
        if ov.active_effect_image.is_some() {
            node.active_effect_image.clone_from(&ov.active_effect_image);
        }
        Some((node, true))
    }
}

/// The marks of `build` on the tree of `data` besides the marks of its paths.
fn build_marks(data: &TreeData, build: &BuildView, cluster: &ClusterGraph) -> BuildMarks {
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
    let annotations = build.evaluated.then_some(&build.tree_annotations);
    let fixed = FixedJewelRadii::new(&data.radii);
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
    BuildMarks {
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

#[cfg(test)]
pub(crate) fn test_tree_node(
    id: u32,
    kind: pob_session::views::tree::nodes::TreeNodeKind,
    name: &str,
) -> TreeNodeView {
    TreeNodeView {
        choice: None,
        only_weapon_set: false,
        quest_flag: false,
        variant_requirement: None,
        unlock_ascendancy: None,
        flavor_text: Vec::new(),
        reminder_text: Vec::new(),
        connection_art: None,
        node_overlay: None,
        active_effect_image: None,
        active_icon: None,
        inactive_icon: None,
        icon: None,
        recipe: Vec::new(),
        mastery_effects: Vec::new(),
        granted_skills: Vec::new(),
        unsupported_lines: Vec::new(),
        stats: Vec::new(),
        ascendancy_name: None,
        ascendancy: false,
        kind,
        y: 0.0,
        x: 0.0,
        name: name.to_owned(),
        id,
    }
}
