//! Links between the nodes of cluster jewel subgraphs (`PassiveSpec.lua:BuildSubgraph`).

use std::collections::{BTreeMap, HashMap};

use pob_core::mod_db::Mod;
use pob_data_gen::tree::PassiveTreeData;

use super::sockets::{ExpansionSocket, expansion_socket, is_child_expansion_socket};
use super::{ClusterSpec, Placement, equipped_cluster_specs, place, subgraph_ids};
use crate::calc::gear::SlotItem;
use crate::item::ParsedItem;

/// Neighbours of each subgraph node and of the socket that holds each cluster jewel.
pub type SubgraphLinks = HashMap<u32, Vec<u32>>;

pub(in crate::calc) fn subgraph_neighbors(
    tree: &PassiveTreeData,
    links: &SubgraphLinks,
    id: u32,
) -> Vec<u32> {
    let tree_edges = tree
        .node(id)
        .filter(|_| !is_child_expansion_socket(id))
        .into_iter()
        .flat_map(|node| node.out_edges.iter().chain(&node.in_edges))
        .copied()
        .filter(|&other| !is_child_expansion_socket(other));
    tree_edges
        .chain(links.get(&id).into_iter().flatten().copied())
        .collect()
}

pub(super) fn link(links: &mut SubgraphLinks, a: u32, b: u32) {
    links.entry(a).or_default().push(b);
    links.entry(b).or_default().push(a);
}

/// Builds the links of every cluster jewel subgraph. Nodes that no spec allocates are included.
pub(in crate::calc) fn subgraph_links(
    entries: &[(SlotItem, ParsedItem, Vec<Mod>)],
) -> SubgraphLinks {
    let clusters = equipped_cluster_specs(entries);
    let mut links = SubgraphLinks::new();
    for &socket_id in clusters.keys() {
        if let Some(exp) = expansion_socket(socket_id)
            && exp.size == 2
        {
            link_subgraph(&clusters, &mut links, socket_id, exp, 0x10000);
        }
    }
    links
}

fn link_subgraph(
    clusters: &HashMap<u32, ClusterSpec>,
    links: &mut SubgraphLinks,
    socket_id: u32,
    exp: ExpansionSocket,
    base_id: u32,
) {
    let Some(cluster) = clusters.get(&socket_id) else {
        return;
    };
    if cluster.layout.size_index > exp.size {
        return;
    }
    let (id_with_exp, subgraph_id) = subgraph_ids(cluster, exp, base_id);
    if cluster.keystone.is_some() {
        link(links, subgraph_id, socket_id);
        return;
    }
    let placed = place(cluster, socket_id);
    link_placement(
        links,
        socket_id,
        subgraph_id,
        cluster.layout.size_index,
        &placed,
    );
    for child in placed.sockets.iter().filter_map(|(_, child)| *child) {
        link_subgraph(clusters, links, child.id, child, id_with_exp);
    }
}

pub(super) fn socket_node_id(subgraph_id: u32, index: u32, socket: Option<ExpansionSocket>) -> u32 {
    socket.map_or(subgraph_id | index, |socket| socket.id)
}

pub(super) fn link_placement(
    links: &mut SubgraphLinks,
    socket_id: u32,
    subgraph_id: u32,
    size_index: u32,
    placed: &Placement,
) {
    // The ring order is the order of the template indices.
    let mut ring: BTreeMap<u32, u32> = placed
        .notable_indices
        .iter()
        .chain(&placed.small_indices)
        .map(|&idx| (idx, subgraph_id | idx))
        .collect();
    for &(idx, child) in &placed.sockets {
        ring.insert(idx, socket_node_id(subgraph_id, idx, child));
    }
    let ids: Vec<u32> = ring.values().copied().collect();
    for pair in ids.windows(2) {
        link(links, pair[0], pair[1]);
    }
    // Only the small cluster is a chain. The others close the ring.
    if let (Some(&first), Some(&last)) = (ids.first(), ids.last())
        && first != last
        && size_index != 0
    {
        link(links, first, last);
    }
    if let Some(&entrance) = ring.get(&0) {
        link(links, entrance, socket_id);
    }
}

#[cfg(test)]
mod tests {
    use super::super::LARGE_LAYOUT;
    use super::*;

    #[test]
    fn large_cluster_nodes_form_a_ring_that_enters_at_the_socket() -> Result<(), &'static str> {
        let mut cluster = ClusterSpec::new(&LARGE_LAYOUT);
        cluster.node_count = Some(3);
        let clusters = HashMap::from([(2491, cluster)]);
        let exp = expansion_socket(2491).ok_or("socket 2491 has no expansion")?;
        assert_eq!(exp.size, 2);
        let mut links = SubgraphLinks::new();
        link_subgraph(&clusters, &mut links, 2491, exp, 0x10000);
        // Small nodes sit at ring indices 0, 4, and 6 of subgraph 0x10000 | 3 << 6 | 2 << 4.
        let ring = [65760_u32, 65764, 65766];
        for id in ring {
            assert_eq!(
                links[&id].len(),
                2 + u32::from(id == ring[0]) as usize,
                "{id}"
            );
        }
        assert!(links[&65760].contains(&2491));
        assert!(links[&65760].contains(&65766));
        assert!(links[&2491].contains(&65760));
        Ok(())
    }

    #[test]
    fn oversized_cluster_does_not_add_links_to_its_socket() -> Result<(), &'static str> {
        let exp = expansion_socket(29712).ok_or("missing medium socket")?;
        let mut cluster = ClusterSpec::new(&LARGE_LAYOUT);
        cluster.node_count = Some(3);
        let clusters = HashMap::from([(exp.id, cluster)]);
        let mut links = SubgraphLinks::new();
        link_subgraph(&clusters, &mut links, exp.id, exp, 0x10000);
        assert_eq!(links, SubgraphLinks::new());
        Ok(())
    }
}
