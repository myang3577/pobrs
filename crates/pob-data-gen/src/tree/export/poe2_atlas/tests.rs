use pob_core::Game;
use pob_game_files::{GraphConnection, GraphGroup, GraphNode, PassiveGraph};

use super::graph::{membership, place_nodes};
use crate::tree::Orbits;

const POE2_SLOTS: [u8; 10] = [1, 12, 24, 24, 72, 72, 72, 24, 72, 144];

fn node(id: u32, orbit: u32, links: &[(u32, i32)]) -> GraphNode {
    GraphNode {
        id,
        orbit,
        orbit_index: 0,
        connections: links
            .iter()
            .map(|&(to, orbit)| GraphConnection { to, orbit })
            .collect(),
    }
}

/// Two trees: root 1 with nodes 2 and 3, and root 10 with node 11.
fn graph(extra_link: Option<(u32, i32)>) -> PassiveGraph {
    let mut first = vec![(2, 0), (3, -4)];
    first.extend(extra_link);
    PassiveGraph {
        graph_type: 1,
        skills_per_orbit: POE2_SLOTS.to_vec(),
        roots: vec![1, 10],
        groups: vec![
            GraphGroup {
                x: 0.0,
                y: 0.0,
                is_proxy: false,
                nodes: vec![node(1, 0, &first), node(2, 2, &[]), node(3, 2, &[])],
            },
            GraphGroup {
                x: 500.0,
                y: 0.0,
                is_proxy: false,
                nodes: vec![node(10, 0, &[(11, i32::MAX)]), node(11, 1, &[])],
            },
        ],
    }
}

#[test]
fn each_node_belongs_to_the_root_that_reaches_it() -> Result<(), String> {
    let roots = membership(&graph(None))?;
    let pairs: Vec<(u32, u32)> = roots.into_iter().collect();
    assert_eq!(pairs, [(1, 1), (2, 1), (3, 1), (10, 10), (11, 10)]);
    Ok(())
}

#[test]
fn a_link_between_trees_or_a_node_without_root_fails() {
    let linked = membership(&graph(Some((11, 0)))).err().unwrap_or_default();
    assert!(linked.contains("links the trees"), "{linked}");
    let mut orphan = graph(None);
    orphan.roots.pop();
    let unreached = membership(&orphan).err().unwrap_or_default();
    assert!(unreached.contains("not linked to a root"), "{unreached}");
}

#[test]
fn placements_keep_the_graph_orbits_of_links_that_are_not_0() -> Result<(), String> {
    let orbits = Orbits::of(Game::Poe2, "1_0");
    let (groups, placements) = place_nodes(&graph(None), orbits)?;
    let ids: Vec<u32> = groups.iter().map(|group| group.id).collect();
    assert_eq!(ids, [1, 2]);
    assert_eq!(groups.first().map(|g| g.orbits.clone()), Some(vec![0, 2]));
    let root = placements.get(&1).ok_or("no root placement")?;
    assert_eq!(root.out, [2, 3]);
    assert_eq!(
        root.connection_orbits.iter().collect::<Vec<_>>(),
        [(&3, &-4)]
    );
    let other = placements.get(&10).ok_or("no second root")?;
    assert_eq!(other.connection_orbits.get(&11), Some(&i32::MAX));
    Ok(())
}

#[test]
fn a_graph_with_other_orbit_slots_fails() {
    let mut other = graph(None);
    other.skills_per_orbit = vec![1, 6, 16];
    assert!(place_nodes(&other, Orbits::of(Game::Poe2, "1_0")).is_err());
}
