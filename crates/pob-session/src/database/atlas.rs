//! The passives of the default Atlas tree of a game.

use std::collections::HashSet;

use pob_build::GameData;
use pob_data_gen::default_atlas_tree_version;
use pob_data_gen::tree::TreeNode;
use pob_data_gen::tree::atlas::{AtlasTreeData, AtlasVariant};

use super::entries::{passive_kind, sorted};
use super::{DatabaseEntry, EntryArt, EntryCard, EntryDetails, EntryFilter};
use crate::SessionError;
use crate::views::tree::atlas::{atlas_node_view, atlas_tree_name};

/// The sprite of an allocated gateway (`PoE` 1). The node has no icon of its own.
const GATEWAY_ICON: &str = "Wormhole";

/// The default Atlas tree. `None` when the data of the game has none.
fn atlas_tree(game_data: &GameData) -> Result<Option<&AtlasTreeData>, SessionError> {
    let variant = AtlasVariant::Standard;
    let has_tree = default_atlas_tree_version(game_data.game).is_some_and(|default| {
        let mut versions = game_data.atlas_tree_versions().into_iter();
        versions.any(|(version, known)| version == default && known == variant)
    });
    if !has_tree {
        return Ok(None);
    }
    Ok(Some(game_data.atlas_tree(None, variant)?))
}

fn is_gateway(tree: &AtlasTreeData, node: &TreeNode) -> bool {
    let mut gateways = tree.gateways.iter();
    gateways.any(|pair| pair.from == node.id || pair.to == node.id)
}

/// The name of the tree that has `node`. `None` for an Atlas with one tree.
fn tree_of<'a>(tree: &'a AtlasTreeData, node: &TreeNode) -> Option<&'a str> {
    if tree.subtrees.is_empty() {
        return None;
    }
    let root = tree.node_info.get(&node.id)?.root;
    let mut subtrees = tree.subtrees.iter();
    let subtree = subtrees.find(|subtree| subtree.start_node == root);
    Some(atlas_tree_name(subtree.map(|tree| tree.name.as_str())))
}

/// The stats of `node`, and the names and the stats of its options. The tree breaks long stats,
/// and a search finds words on both sides of a break.
fn lines_of(node: &TreeNode) -> Vec<String> {
    let options = node.variants.iter();
    let options = options.flat_map(|option| std::iter::once(&option.name).chain(&option.stats));
    let lines = node.stats.iter().chain(options);
    lines
        .filter(|line| !line.is_empty())
        .map(|line| line.replace('\n', " "))
        .collect()
}

/// The passives with an effect. Passives of the same tree with the same name and the same lines are
/// one entry.
pub(super) fn entries(game_data: &GameData) -> Result<Vec<DatabaseEntry>, SessionError> {
    let Some(tree) = atlas_tree(game_data)? else {
        return Ok(Vec::new());
    };
    let mut seen = HashSet::new();
    let entries = tree.tree.nodes.iter().filter_map(|node| {
        let lines = lines_of(node);
        if node.name.is_empty() || lines.is_empty() {
            return None;
        }
        let is_gateway = is_gateway(tree, node);
        let kind = if is_gateway {
            "Gateway"
        } else {
            passive_kind(node)
        };
        let subtree = tree_of(tree, node);
        if !seen.insert((&node.name, kind, subtree, lines.clone())) {
            return None;
        }
        let icon = node.active_icon.as_ref().or(node.icon.as_ref());
        Some(DatabaseEntry {
            key: node.id.to_string(),
            name: node.name.clone(),
            detail: subtree.map_or_else(|| kind.to_owned(), |subtree| format!("{kind}, {subtree}")),
            filters: [EntryFilter::Kind(kind.to_owned())]
                .into_iter()
                .chain(subtree.map(|subtree| EntryFilter::Tree(subtree.to_owned())))
                .collect(),
            lines,
            legacy_lines: Vec::new(),
            art: if is_gateway {
                EntryArt::AtlasIcon(GATEWAY_ICON.to_owned())
            } else {
                icon.cloned().map_or(EntryArt::None, EntryArt::AtlasIcon)
            },
        })
    });
    Ok(sorted(entries.collect()))
}

/// The card of the passive with the node ID `key`.
pub(super) fn details(
    game_data: &GameData,
    key: &str,
) -> Result<Option<EntryDetails>, SessionError> {
    let tree = atlas_tree(game_data)?;
    let node = tree.and_then(|tree| Some((tree, tree.tree.node(key.parse().ok()?)?)));
    Ok(node.map(|(tree, node)| EntryDetails {
        card: EntryCard::AtlasPassive(Box::new(atlas_node_view(tree, node, (0.0, 0.0)))),
        sections: Vec::new(),
    }))
}
