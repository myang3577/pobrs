//! Build-specific positions for `PoE` 1 cluster jewel passives.

use std::collections::{HashMap, HashSet};

use pob_core::Game;
use pob_core::build_xml::BuildDocument;
use pob_data_gen::tree::{NodeKind, PassiveTreeData};

use super::graph::{SubgraphLinks, link, link_placement, socket_node_id, subgraph_neighbors};
use super::small_passives::small_passive_name;
use super::sockets::{EXPANSION_SOCKETS, ExpansionSocket, orbit_offset};
use super::{
    CLUSTER_BASES, ClusterLayout, ClusterSpec, NodeIndex, cluster_specs, index_tree_nodes,
};
use super::{place, subgraph_ids};
use crate::calc::config::Config;
use crate::calc::gear;
use crate::calc::setup::active_spec;
use crate::item::{ItemBase, ItemBases, apply_value_scalar};
use crate::mod_parser::ModParser;

/// A passive in a mounted cluster jewel, including its child sockets.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClusterNode {
    /// Synthetic passive id or the original id of a child expansion socket.
    pub id: u32,
    /// Display name.
    pub name: String,
    /// Passive tree node classification.
    pub kind: NodeKind,
    /// Display lines with the jewel's small passive effect applied where applicable.
    pub stats: Vec<String>,
    /// Optional upstream icon path for notables, keystones, or child sockets.
    pub icon: Option<String>,
    /// Tree group that supplies the origin of this subgraph.
    pub group_id: u32,
    /// Orbit within the group.
    pub orbit: u32,
    /// Position in the tree's orbit index space.
    pub orbit_index: u32,
}

/// Passives and bidirectional links of the active cluster jewel subgraphs.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ClusterSubgraphs {
    /// All passives of each mounted jewel, including passives that can still be allocated.
    pub nodes: Vec<ClusterNode>,
    /// Adjacency lists, including links to the outer tree sockets.
    pub links: SubgraphLinks,
}

impl ClusterSubgraphs {
    /// Returns neighbors in the base tree and mounted subgraphs.
    ///
    /// Only subgraph links can connect to sockets inside a cluster jewel.
    #[must_use]
    pub fn neighbors_for(&self, tree: &PassiveTreeData, node_id: u32) -> Vec<u32> {
        subgraph_neighbors(tree, &self.links, node_id)
    }
}

/// Builds the subgraphs for cluster jewels mounted in allocated sockets in the active tree spec.
#[must_use]
pub fn cluster_subgraphs(
    doc: &BuildDocument,
    tree: &PassiveTreeData,
    parser: &ModParser,
) -> ClusterSubgraphs {
    let mut subgraphs = ClusterSubgraphs::default();
    if doc.game != Game::Poe1 || tree.game != Game::Poe1 {
        return subgraphs;
    }
    let Some(spec) = active_spec(doc) else {
        return subgraphs;
    };
    let mut options = ItemBases::default();
    for &(name, _) in CLUSTER_BASES {
        // Magic jewel names can include affixes around the base name.
        options.insert(ItemBase {
            name: name.to_owned(),
            item_type: "Jewel".to_owned(),
            ..ItemBase::default()
        });
    }
    let ignore_jewel_limits = Config::new(doc.active_config()).flag("ignoreJewelLimits");
    let clusters = cluster_specs(
        gear::socketed_jewels(doc, spec, &options, parser, ignore_jewel_limits),
        parser,
    );
    if clusters.is_empty() {
        return subgraphs;
    }
    let ctx = LayoutContext {
        tree,
        nodes: index_tree_nodes(tree),
        clusters,
        allocated: spec.nodes.iter().copied().collect(),
    };
    for &socket in EXPANSION_SOCKETS.iter().filter(|socket| socket.parent == 0) {
        ctx.mount(&mut subgraphs, socket, 0x10000);
    }
    subgraphs
}

struct LayoutContext<'a> {
    tree: &'a PassiveTreeData,
    nodes: NodeIndex<'a>,
    clusters: HashMap<u32, ClusterSpec>,
    allocated: HashSet<u32>,
}

impl LayoutContext<'_> {
    fn proxy_group(&self, proxy: u32) -> Option<u32> {
        self.tree.node(proxy)?.group_id.or_else(|| {
            // The exporter keeps position proxies in group membership for cluster layout.
            self.tree
                .groups
                .iter()
                .find(|group| group.nodes.contains(&proxy))
                .map(|group| group.id)
        })
    }

    fn mount(&self, out: &mut ClusterSubgraphs, socket: ExpansionSocket, base_id: u32) {
        if !self.allocated.contains(&socket.id) {
            return;
        }
        let Some(cluster) = self.clusters.get(&socket.id) else {
            return;
        };
        if cluster.layout.size_index > socket.size {
            return;
        }
        let Some(group_id) = self.proxy_group(socket.proxy) else {
            return;
        };
        let (id_with_exp, subgraph_id) = subgraph_ids(cluster, socket, base_id);
        if let Some(name) = &cluster.keystone {
            out.nodes.push(ClusterNode {
                id: subgraph_id,
                name: name.clone(),
                kind: NodeKind::Keystone,
                stats: self.stats(name),
                icon: self.icon(name),
                group_id,
                orbit: 0,
                orbit_index: 1,
            });
            link(&mut out.links, subgraph_id, socket.id);
            return;
        }
        let Some(offset) = orbit_offset(socket.proxy, cluster.layout.size_index as usize) else {
            return;
        };
        let geometry = Geometry {
            group_id,
            layout: cluster.layout,
            offset,
        };
        let placed = place(cluster, socket.id);
        let small_name = small_passive_name(cluster.layout.size_index, &cluster.small_stats);
        let scale = cluster.small_scale();
        let small_stats: Vec<_> = cluster
            .small_lines()
            .map(|line| scaled_stat(line, scale))
            .collect();
        out.nodes.extend(placed.small_indices.iter().map(|&index| {
            geometry.node(
                subgraph_id | index,
                index,
                small_name.to_owned(),
                NodeKind::Normal,
                small_stats.clone(),
                None,
            )
        }));
        out.nodes
            .extend(
                placed
                    .notables
                    .iter()
                    .zip(&placed.notable_indices)
                    .map(|(name, &index)| {
                        geometry.node(
                            subgraph_id | index,
                            index,
                            name.clone(),
                            NodeKind::Notable,
                            self.stats(name),
                            self.icon(name),
                        )
                    }),
            );
        out.nodes
            .extend(placed.sockets.iter().map(|&(index, child)| {
                let id = socket_node_id(subgraph_id, index, child);
                let tree_node = self.tree.node(id);
                let name = tree_node.map_or("Jewel Socket", |node| node.name.as_str());
                let icon = tree_node.and_then(|node| node.icon.clone());
                geometry.node(
                    id,
                    index,
                    name.to_owned(),
                    NodeKind::JewelSocket,
                    Vec::new(),
                    icon,
                )
            }));
        link_placement(
            &mut out.links,
            socket.id,
            subgraph_id,
            cluster.layout.size_index,
            &placed,
        );
        for child in placed.sockets.into_iter().filter_map(|(_, child)| child) {
            self.mount(out, child, id_with_exp);
        }
    }

    fn stats(&self, name: &str) -> Vec<String> {
        self.nodes
            .regular
            .get(&name.to_ascii_lowercase())
            .map_or_else(Vec::new, |node| node.stats.clone())
    }

    fn icon(&self, name: &str) -> Option<String> {
        self.nodes
            .regular
            .get(&name.to_ascii_lowercase())
            .and_then(|node| node.icon.clone())
    }
}

struct Geometry {
    group_id: u32,
    layout: &'static ClusterLayout,
    offset: u32,
}

impl Geometry {
    fn node(
        &self,
        id: u32,
        index: u32,
        name: String,
        kind: NodeKind,
        stats: Vec<String>,
        icon: Option<String>,
    ) -> ClusterNode {
        let total = self.layout.total_indices;
        let slots = if self.layout.size_index == 0 { 6 } else { 16 };
        ClusterNode {
            id,
            name,
            kind,
            stats,
            icon,
            group_id: self.group_id,
            orbit: self.layout.size_index + 1,
            orbit_index: translate_orbit_index((index + self.offset) % total, total, slots),
        }
    }
}

fn translate_orbit_index(index: u32, total: u32, slots: u32) -> u32 {
    match (total, slots) {
        (12, 16) => [0, 1, 3, 4, 5, 7, 8, 9, 11, 12, 13, 15][index as usize],
        _ => index,
    }
}

fn scaled_stat(stat: &str, scale: f64) -> String {
    let range = stat
        .strip_prefix("Adds ")
        .and_then(|line| line.split_once(" to "));
    let numbers = 1 + usize::from(
        range.is_some_and(|(_, max)| max.starts_with(|c: char| c.is_ascii_digit())),
    );
    let fractional = stat
        .as_bytes()
        .windows(3)
        .any(|bytes| bytes[0].is_ascii_digit() && bytes[1] == b'.' && bytes[2].is_ascii_digit());
    let regenerates = stat.contains("Regenerate ");
    let precision = if stat.contains("Leeched as") || regenerates && stat.contains('%') {
        Some(2)
    } else if fractional || regenerates {
        Some(1)
    } else {
        None
    };
    apply_value_scalar(stat, scale, None, numbers, precision)
}

#[cfg(test)]
mod tests {
    use super::scaled_stat;

    #[test]
    fn scaled_stat_keeps_two_decimal_places_for_percent_regeneration() {
        assert_eq!(
            scaled_stat("Minions Regenerate 0.15% of Life per Second", 1.25),
            "Minions Regenerate 0.18% of Life per Second"
        );
        assert_eq!(
            scaled_stat("Regenerate 0.25% of Life per Second", 1.25),
            "Regenerate 0.31% of Life per Second"
        );
    }

    #[test]
    fn scaled_stat_scales_both_ends_of_added_damage_range() {
        assert_eq!(
            scaled_stat("Adds 4 to 10 Fire Damage to Attacks", 1.25),
            "Adds 5 to 12 Fire Damage to Attacks"
        );
    }
}
