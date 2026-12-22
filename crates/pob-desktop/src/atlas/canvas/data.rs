//! The Atlas tree that the canvas draws: its graph, its art, and the tooltip text of its nodes.

use std::sync::Arc;

use gpui::{App, Task};
use pob_data_gen::assets::GameAssetManifest;
use pob_data_gen::tree::atlas::{AtlasNodeInfo, AtlasTreeData};
use pob_data_gen::tree::{NodeVariant, TreeNode};
use pob_session::SessionError;
use pob_session::assets::AssetStore;
use pob_session::views::tree::nodes::{NodeChoice, NodeVariantView, TreeNodeView, tree_node_view};
use pob_tree_model::art::TreeArt;
use pob_tree_model::layout::{GraphNode, TreeGraph};
use rustc_hash::FxHashMap;

use crate::tabs::tree::raster::ArtPixmaps;
use crate::tabs::tree::raster::art_cache::{TreeArtCache, VersionArt};

/// One Atlas tree, ready to draw.
#[derive(Debug)]
pub struct AtlasCanvasData {
    pub(super) graph: Arc<TreeGraph>,
    /// The art. `None` when the export has no Atlas art of the version.
    pub(super) art: Option<Arc<TreeArt>>,
    pub(super) pixmaps: Arc<ArtPixmaps>,
    /// The tooltip views of the nodes that the pointer finds, by node id.
    nodes: FxHashMap<u32, TreeNodeView>,
    /// Option icons that differ from their choice node's default icon, by `(node_id, effect_id)`.
    variant_icons: FxHashMap<(u32, u32), String>,
    /// The tooltip header art.
    pub(super) manifest: Option<Arc<GameAssetManifest>>,
}

impl AtlasCanvasData {
    /// Reads `tree` and its art from `assets` on a background thread.
    pub fn load(
        tree: Arc<AtlasTreeData>,
        assets: AssetStore,
        cx: &mut App,
    ) -> Task<Result<Arc<Self>, SessionError>> {
        let art_cache = cx.default_global::<TreeArtCache>().clone();
        cx.background_executor()
            .spawn(async move { Self::new(&tree, &assets, &art_cache).map(Arc::new) })
    }

    /// Reads `tree` and the Atlas art of its version from `assets` and `art_cache`.
    ///
    /// # Errors
    ///
    /// Returns an error if the asset manifest of the game of `tree` cannot be read.
    pub(crate) fn new(
        tree: &AtlasTreeData,
        assets: &AssetStore,
        art_cache: &TreeArtCache,
    ) -> Result<Self, SessionError> {
        let graph = TreeGraph::from_atlas(tree);
        let game = graph.game();
        let VersionArt { art, pixmaps } = art_cache.atlas_art(assets, game, graph.version())?;
        let inert = |node: &&GraphNode| graph.atlas().is_some_and(|atlas| atlas.is_inert(node.id));
        let nodes = graph
            .nodes()
            .iter()
            .filter(|node| !inert(node))
            .filter_map(|shown| {
                let node = tree.tree.node(shown.id)?;
                let mut view =
                    tree_node_view(&tree.tree, node, (shown.position.x, shown.position.y));
                let unlock = tree.node_info.get(&node.id).map_or_default(unlock_lines);
                view.choice = choice_of(node, &unlock);
                view.reminder_text.extend(unlock);
                Some((node.id, view))
            })
            .collect();
        let variant_icons = tree
            .tree
            .nodes
            .iter()
            .flat_map(|node| {
                node.variants.iter().filter_map(|variant| {
                    let icon = variant.icon.as_deref()?;
                    (Some(icon) != node.icon.as_deref())
                        .then(|| ((node.id, variant.effect_id), icon.to_owned()))
                })
            })
            .collect();
        Ok(Self {
            graph: Arc::new(graph),
            art,
            pixmaps,
            nodes,
            variant_icons,
            manifest: assets.game_asset_manifest(game)?,
        })
    }

    /// The icon key of option `effect_id` on choice node `node_id` when it differs from the
    /// node's own icon.
    #[must_use]
    pub(super) fn variant_icon(&self, node_id: u32, effect_id: u32) -> Option<&str> {
        self.variant_icons
            .get(&(node_id, effect_id))
            .map(String::as_str)
    }

    /// The graph of the tree, for the search and the paths of the owner.
    #[must_use]
    pub fn graph(&self) -> &TreeGraph {
        &self.graph
    }

    /// The tooltip view of node `id` with the effect `chosen` of a choice node. `None` for a
    /// node that the pointer does not find.
    pub(super) fn node_view(&self, id: u32, chosen: Option<u32>) -> Option<TreeNodeView> {
        let mut view = self.nodes.get(&id)?.clone();
        let variant = match (&view.choice, chosen) {
            (Some(NodeChoice::Variant { variants }), Some(effect)) => variants
                .iter()
                .find(|variant| variant.effect_id == effect)
                .cloned(),
            _ => None,
        };
        if let Some(variant) = variant {
            view.name = variant.name;
            view.stats = variant.stats;
            view.reminder_text = variant.reminder_text;
            view.choice = None;
        }
        Some(view)
    }
}

/// The lines of the area levels that a `PoE` 2 Atlas node applies to and of the game
/// requirement that unlocks it. The planner shows them and does not enforce them.
fn unlock_lines(info: &AtlasNodeInfo) -> Vec<String> {
    let area_level = info
        .area_level
        .map(|level| format!("Applies to Level {level}+ Areas"));
    area_level
        .into_iter()
        .chain(info.requirement.clone())
        .collect()
}

/// The options of a choice node. An option without a name keeps the name of the node. The
/// reminder lines of an option replace those of the node, and the `unlock` lines of the node
/// follow them.
fn choice_of(node: &TreeNode, unlock: &[String]) -> Option<NodeChoice> {
    let option = |variant: &NodeVariant| NodeVariantView {
        effect_id: variant.effect_id,
        name: if variant.name.is_empty() {
            node.name.clone()
        } else {
            variant.name.clone()
        },
        stats: variant.stats.clone(),
        reminder_text: [variant.reminder_text.as_slice(), unlock].concat(),
        unsupported_lines: Vec::new(),
    };
    (!node.variants.is_empty()).then(|| NodeChoice::Variant {
        variants: node.variants.iter().map(option).collect(),
    })
}
