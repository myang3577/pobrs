//! Links between the nodes of cluster jewel subgraphs (`PassiveSpec.lua:BuildSubgraph`).

use std::collections::{BTreeMap, HashMap, HashSet, VecDeque};

use pob_data_gen::tree::{NodeKind, PassiveTreeData, TreeClass};

use super::sockets::{ExpansionSocket, expansion_socket, is_child_expansion_socket};
use super::{ClusterJewels, ClusterSpec, Placement, place, subgraph_ids};

/// Neighbors of each subgraph node and of the socket that holds each cluster jewel.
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

/// Node id of the start of a class.
pub(in crate::calc) fn class_start_id(tree: &PassiveTreeData, class: &TreeClass) -> Option<u32> {
    class.start_node.or_else(|| {
        tree.nodes
            .iter()
            .find(|n| n.class_start_index == Some(class.id))
            .map(|n| n.id)
    })
}

/// Shortest path of allocated nodes from `root` to the class start (`GetShortestPathToClassStart`
/// in `PassiveSpec.lua`). The path starts with `root` and ends with the node next to the start.
/// It is `None` when `root` is not allocated or no allocated path exists.
pub(in crate::calc) fn path_to_class_start(
    tree: &PassiveTreeData,
    links: &SubgraphLinks,
    alloc: &HashSet<u32>,
    start_id: u32,
    root_id: u32,
) -> Option<Vec<u32>> {
    if !alloc.contains(&root_id) {
        return None;
    }
    let kind_of = |id: u32| tree.node(id).map(|node| node.kind);
    let mut parents = HashMap::from([(root_id, root_id)]);
    let mut queue = VecDeque::from([root_id]);
    while let Some(id) = queue.pop_front() {
        for neighbor in subgraph_neighbors(tree, links, id) {
            if neighbor == start_id {
                let mut path = vec![id];
                let mut current = id;
                while current != root_id {
                    current = *parents.get(&current)?;
                    path.push(current);
                }
                path.reverse();
                return Some(path);
            }
            if alloc.contains(&neighbor)
                && kind_of(id) != Some(NodeKind::Mastery)
                && !matches!(
                    kind_of(neighbor),
                    Some(NodeKind::ClassStart | NodeKind::AscendancyStart)
                )
                && !parents.contains_key(&neighbor)
            {
                parents.insert(neighbor, id);
                queue.push_back(neighbor);
            }
        }
    }
    None
}

pub(super) fn link(links: &mut SubgraphLinks, a: u32, b: u32) {
    links.entry(a).or_default().push(b);
    links.entry(b).or_default().push(a);
}

/// Builds the links of every cluster jewel subgraph. Nodes that no spec allocates are included.
pub(in crate::calc) fn subgraph_links(ClusterJewels(clusters): &ClusterJewels) -> SubgraphLinks {
    let mut links = SubgraphLinks::new();
    for &socket_id in clusters.keys() {
        if let Some(exp) = expansion_socket(socket_id)
            && exp.size == 2
        {
            link_subgraph(clusters, &mut links, socket_id, exp, 0x10000);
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
    use pob_core::Game;

    use super::super::ClusterLayout;
    use super::*;

    /// The Large Cluster Jewel ring of the shipped game data.
    fn large_layout() -> ClusterLayout {
        let (data, _) = pob_fixtures::shipped_parser_inputs(Game::Poe1);
        data.cluster_jewels
            .iter()
            .find(|jewel| jewel.size == "Large")
            .map_or_default(ClusterLayout::new)
    }

    #[test]
    fn large_cluster_nodes_form_a_ring_that_enters_at_the_socket() -> Result<(), &'static str> {
        let mut cluster = ClusterSpec::new(large_layout());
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
        let mut cluster = ClusterSpec::new(large_layout());
        cluster.node_count = Some(3);
        let clusters = HashMap::from([(exp.id, cluster)]);
        let mut links = SubgraphLinks::new();
        link_subgraph(&clusters, &mut links, exp.id, exp, 0x10000);
        assert_eq!(links, SubgraphLinks::new());
        Ok(())
    }
}
