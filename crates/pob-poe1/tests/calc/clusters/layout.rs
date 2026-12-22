use pob_core::Game;
use pob_core::build_xml::BuildDocument;
use pob_data_gen::tree::{NodeKind, PassiveTreeData, TreeGroup};
use pob_poe1::calc::{ClusterSubgraphs, calculate_build, cluster_subgraphs};

use super::cluster_bundle;
use crate::calc::fixtures::START_NODE;
use crate::{Gear, Node, START, Spec, TestResult, build_xml, constants, item, tree};

pub(super) const OUTER: u32 = 7960;
const MEDIUM_SOCKET: u32 = 29712;
const MIDDLE_MEDIUM_SOCKET: u32 = 48679;
const OTHER_MEDIUM_SOCKET: u32 = 9408;
const SMALL_SOCKET: u32 = 12613;
pub(super) const LARGE_ENTRANCE: u32 = 65_568;
const MEDIUM_ENTRANCE: u32 = 65_552;
const SMALL_ENTRANCE: u32 = 65_536;

pub(super) fn cluster_tree() -> Result<PassiveTreeData, Box<dyn std::error::Error>> {
    let mut tree = tree(&[
        START_NODE,
        Node(OUTER, "Large Jewel Socket", "jewel_socket", &[]),
        Node(MEDIUM_SOCKET, "Medium Jewel Socket", "jewel_socket", &[]),
        Node(
            MIDDLE_MEDIUM_SOCKET,
            "Medium Jewel Socket",
            "jewel_socket",
            &[],
        ),
        Node(
            OTHER_MEDIUM_SOCKET,
            "Medium Jewel Socket",
            "jewel_socket",
            &[],
        ),
        Node(SMALL_SOCKET, "Small Jewel Socket", "jewel_socket", &[]),
        Node(43989, "Position Proxy", "normal", &[]),
        Node(55706, "Position Proxy", "normal", &[]),
        Node(40114, "Position Proxy", "normal", &[]),
        Node(3000, "Deep Cuts", "notable", &["+25 to maximum Life"]),
        Node(3001, "Smite the Weak", "notable", &["+10 to Strength"]),
        Node(
            3002,
            "Lone Messenger",
            "keystone",
            &["You can only have one Herald"],
        ),
    ])?;
    for (proxy, group_id) in [(43989, 262), (55706, 214), (40114, 193)] {
        let node = tree
            .nodes
            .iter_mut()
            .find(|node| node.id == proxy)
            .ok_or("missing proxy")?;
        node.group_id = Some(group_id);
        tree.groups.push(TreeGroup {
            id: group_id,
            x: f64::from(group_id),
            y: 0.0,
            orbits: vec![1, 2, 3],
            nodes: vec![proxy],
            background: None,
        });
    }
    Ok(tree)
}

pub(super) fn cluster_build(nodes: &[u32]) -> Result<BuildDocument, Box<dyn std::error::Error>> {
    let gear = [
        Gear {
            slot: "Jewel 7960",
            text: item(
                "Large Cluster Jewel",
                &[
                    "Adds 8 Passive Skills",
                    "2 Added Passive Skills are Jewel Sockets",
                    "Added Small Passive Skills grant: 12% increased Damage with Bows",
                    "Added Small Passive Skills also grant: +10 to Strength",
                    "Added Small Passive Skills have 20% increased Effect",
                    "1 Added Passive Skill is Deep Cuts",
                    "1 Added Passive Skill is Smite the Weak",
                ],
            ),
        },
        Gear {
            slot: "Jewel 29712",
            text: "Rarity: MAGIC\nStalwart Medium Cluster Jewel of the Test\nImplicits: 0\n\
                Adds 4 Passive Skills\n1 Added Passive Skill is a Jewel Socket\n\
                Added Small Passive Skills grant: 10% increased Damage over Time"
                .to_owned(),
        },
        Gear {
            slot: "Jewel 12613",
            text: item(
                "Small Cluster Jewel",
                &[
                    "Adds 2 Passive Skills",
                    "Added Small Passive Skills grant: 4% increased maximum Life",
                ],
            ),
        },
    ];
    build_xml(&Spec {
        gear: &gear,
        nodes,
        tree_xml: r#"<Sockets><Socket nodeId="7960" itemId="1"/><Socket nodeId="29712" itemId="2"/><Socket nodeId="12613" itemId="3"/></Sockets>"#,
        ..Spec::default()
    })
}

fn outer_cluster_build(
    text: String,
    nodes: &[u32],
) -> Result<BuildDocument, Box<dyn std::error::Error>> {
    build_xml(&Spec {
        gear: &[Gear {
            slot: "Jewel 7960",
            text,
        }],
        nodes,
        tree_xml: r#"<Sockets><Socket nodeId="7960" itemId="1"/></Sockets>"#,
        ..Spec::default()
    })
}

#[test]
fn large_cluster_uses_proxy_geometry_and_scaled_passive_stats() -> TestResult {
    let graph = cluster_subgraphs(&cluster_build(&[OUTER])?, &cluster_tree()?, crate::parser());
    assert_eq!(graph.nodes.len(), 8);
    assert!(graph.nodes.iter().all(|node| {
        node.group_id == 262
            && node.orbit == 3
            && node.orbit_index < 16
            && node.kind != NodeKind::Mastery
            && node.id != LARGE_ENTRANCE + 12
    }));
    for (id, index) in [(MEDIUM_SOCKET, 12), (OTHER_MEDIUM_SOCKET, 1)] {
        let child = graph
            .nodes
            .iter()
            .find(|node| node.id == id)
            .ok_or("missing child socket")?;
        assert_eq!(child.kind, NodeKind::JewelSocket);
        assert_eq!(child.name, "Medium Jewel Socket");
        assert_eq!(child.orbit_index, index);
    }
    let entrance = graph
        .nodes
        .iter()
        .find(|node| node.id == LARGE_ENTRANCE)
        .ok_or("missing entrance")?;
    assert_eq!(entrance.kind, NodeKind::Normal);
    assert_eq!(entrance.name, "Bow Damage");
    assert_eq!(entrance.orbit_index, 7);
    assert_eq!(
        entrance.stats,
        ["14% increased Damage with Bows", "+12 to Strength"]
    );
    let notable = graph
        .nodes
        .iter()
        .find(|node| node.name == "Deep Cuts")
        .ok_or("missing notable")?;
    assert_eq!(notable.kind, NodeKind::Notable);
    assert_eq!(notable.stats, ["+25 to maximum Life"]);
    assert!(
        graph
            .nodes
            .iter()
            .filter(|node| node.kind != NodeKind::JewelSocket)
            .all(|node| node.id >= 65_536)
    );
    assert_eq!(graph.links[&OUTER], [LARGE_ENTRANCE]);
    assert!(
        graph
            .links
            .iter()
            .all(|(id, adjacent)| { adjacent.iter().all(|other| graph.links[other].contains(id)) })
    );
    Ok(())
}

#[test]
fn nested_clusters_mount_at_allocated_sockets_in_the_active_spec() -> TestResult {
    let tree = cluster_tree()?;
    let mut doc = cluster_build(&[OUTER, MEDIUM_SOCKET, SMALL_SOCKET])?;
    let mut inactive = doc.specs[0].clone();
    inactive.nodes.clear();
    doc.specs.insert(0, inactive);
    doc.active_spec = 2;
    let graph = cluster_subgraphs(&doc, &tree, crate::parser());
    for (socket, entrance, geometry) in [
        (OUTER, LARGE_ENTRANCE, (262, 3, 7)),
        (MEDIUM_SOCKET, MEDIUM_ENTRANCE, (214, 2, 4)),
        (SMALL_SOCKET, SMALL_ENTRANCE, (193, 1, 1)),
    ] {
        let node = graph
            .nodes
            .iter()
            .find(|node| node.id == entrance)
            .ok_or("missing entrance")?;
        assert_eq!((node.group_id, node.orbit, node.orbit_index), geometry);
        assert!(graph.links[&socket].contains(&entrance));
        assert!(graph.links[&entrance].contains(&socket));
    }
    let cut = cluster_subgraphs(
        &cluster_build(&[OUTER, SMALL_SOCKET])?,
        &tree,
        crate::parser(),
    );
    assert!(cut.nodes.iter().any(|node| node.id == MEDIUM_SOCKET));
    assert!(
        !cut.nodes
            .iter()
            .any(|node| node.id == MEDIUM_ENTRANCE || node.id == SMALL_ENTRANCE)
    );
    Ok(())
}

#[test]
fn no_subgraph_mounts_when_the_outer_socket_is_unallocated() -> TestResult {
    let graph = cluster_subgraphs(
        &cluster_build(&[MEDIUM_SOCKET, SMALL_SOCKET])?,
        &cluster_tree()?,
        crate::parser(),
    );
    assert_eq!(graph, ClusterSubgraphs::default());
    Ok(())
}

#[test]
fn keystone_cluster_mounts_at_the_proxy_origin() -> TestResult {
    let doc = outer_cluster_build(
        item("Large Cluster Jewel", &["Adds Lone Messenger"]),
        &[OUTER],
    )?;
    let graph = cluster_subgraphs(&doc, &cluster_tree()?, crate::parser());
    let [node] = graph.nodes.as_slice() else {
        return Err("expected one keystone node".into());
    };
    assert_eq!(node.id, LARGE_ENTRANCE);
    assert_eq!(node.kind, NodeKind::Keystone);
    assert_eq!(node.stats, ["You can only have one Herald"]);
    assert_eq!((node.group_id, node.orbit, node.orbit_index), (262, 0, 1));
    assert_eq!(graph.links[&OUTER], [node.id]);
    Ok(())
}

#[test]
fn voices_mounts_three_sockets_and_nothingness_passives() -> TestResult {
    let voices = "Rarity: UNIQUE\nVoices\nLarge Cluster Jewel\nImplicits: 0\n\
                  Adds 3 Jewel Socket Passive Skills\nAdds 3 Small Passive Skills which grant nothing";
    let doc = outer_cluster_build(voices.to_owned(), &[OUTER])?;
    let graph = cluster_subgraphs(&doc, &cluster_tree()?, crate::parser());
    let (sockets, small): (Vec<_>, Vec<_>) = graph
        .nodes
        .iter()
        .partition(|node| node.kind == NodeKind::JewelSocket);
    assert_eq!(
        sockets.iter().map(|node| node.id).collect::<Vec<_>>(),
        [MEDIUM_SOCKET, OTHER_MEDIUM_SOCKET, MIDDLE_MEDIUM_SOCKET,]
    );
    assert_eq!(small.len(), 3);
    assert!(small.iter().all(|node| node.kind == NodeKind::Normal
        && node.name == "Nothingness"
        && node.stats.is_empty()));
    Ok(())
}

#[test]
fn single_socket_large_cluster_uses_the_middle_child_socket() -> TestResult {
    let doc = outer_cluster_build(
        item(
            "Large Cluster Jewel",
            &[
                "Adds 8 Passive Skills",
                "1 Added Passive Skill is a Jewel Socket",
            ],
        ),
        &[OUTER],
    )?;
    let graph = cluster_subgraphs(&doc, &cluster_tree()?, crate::parser());
    let sockets: Vec<_> = graph
        .nodes
        .iter()
        .filter(|node| node.kind == NodeKind::JewelSocket)
        .map(|node| (node.id, node.orbit_index))
        .collect();
    assert_eq!(sockets, [(MIDDLE_MEDIUM_SOCKET, 15)]);
    Ok(())
}

#[test]
fn smaller_cluster_jewels_mount_directly_in_a_large_socket() -> TestResult {
    let tree = cluster_tree()?;
    for (base, entrance, orbit, index) in [
        ("Small Cluster Jewel", SMALL_ENTRANCE, 1, 3),
        ("Medium Cluster Jewel", MEDIUM_ENTRANCE, 2, 7),
    ] {
        let doc = outer_cluster_build(item(base, &["Adds 2 Passive Skills"]), &[OUTER])?;
        let graph = cluster_subgraphs(&doc, &tree, crate::parser());
        assert_eq!(graph.nodes.len(), 2);
        assert_eq!(graph.links[&OUTER], [entrance]);
        let node = graph
            .nodes
            .iter()
            .find(|node| node.id == entrance)
            .ok_or("missing smaller cluster entrance")?;
        assert_eq!(
            (node.group_id, node.orbit, node.orbit_index),
            (262, orbit, index)
        );
    }
    Ok(())
}

#[test]
fn poe2_document_or_tree_has_no_cluster_subgraphs() -> TestResult {
    let mut tree = cluster_tree()?;
    let mut doc = cluster_build(&[OUTER])?;
    doc.game = Game::Poe2;
    assert_eq!(
        cluster_subgraphs(&doc, &tree, crate::parser()),
        ClusterSubgraphs::default()
    );
    doc.game = Game::Poe1;
    tree.game = Game::Poe2;
    assert_eq!(
        cluster_subgraphs(&doc, &tree, crate::parser()),
        ClusterSubgraphs::default()
    );
    Ok(())
}

#[test]
fn cluster_neighbors_keep_subgraph_links_and_drop_base_edges_at_child_sockets() -> TestResult {
    let mut tree = cluster_tree()?;
    for (id, other) in [
        (OUTER, MEDIUM_SOCKET),
        (OUTER, START),
        (MEDIUM_SOCKET, OTHER_MEDIUM_SOCKET),
        (OTHER_MEDIUM_SOCKET, MEDIUM_SOCKET),
    ] {
        let node = tree
            .nodes
            .iter_mut()
            .find(|node| node.id == id)
            .ok_or("missing socket")?;
        node.out_edges.push(other);
    }
    let graph = cluster_subgraphs(&cluster_build(&[OUTER])?, &tree, crate::parser());
    assert_eq!(tree.neighbors(MEDIUM_SOCKET), [OTHER_MEDIUM_SOCKET]);
    assert_eq!(
        graph.neighbors_for(&tree, MEDIUM_SOCKET),
        graph.links[&MEDIUM_SOCKET]
    );
    assert_eq!(graph.neighbors_for(&tree, OUTER), [START, LARGE_ENTRANCE]);
    let allocated = [
        LARGE_ENTRANCE,
        MEDIUM_SOCKET,
        OTHER_MEDIUM_SOCKET,
        LARGE_ENTRANCE + 2,
    ];
    assert_eq!(
        tree.validate_allocated_from_roots_with(&[OUTER], &allocated, |id| graph
            .neighbors_for(&tree, id)),
        [MEDIUM_SOCKET, LARGE_ENTRANCE, LARGE_ENTRANCE + 2]
    );
    Ok(())
}

#[test]
fn cluster_layout_uses_group_membership_for_unpositioned_proxies() -> TestResult {
    let mut tree = cluster_tree()?;
    let doc = cluster_build(&[OUTER, MEDIUM_SOCKET, SMALL_SOCKET])?;
    let expected = cluster_subgraphs(&doc, &tree, crate::parser());
    assert!(expected.links.contains_key(&OUTER));
    for node in &mut tree.nodes {
        if node.name == "Position Proxy" {
            node.group_id = None;
        }
    }
    assert_eq!(cluster_subgraphs(&doc, &tree, crate::parser()), expected);
    Ok(())
}

#[test]
fn oversized_cluster_has_no_layout_or_allocated_passive_stats() -> TestResult {
    let tree = cluster_tree()?;
    // A Large jewel in the first Medium socket would reuse the outer Large subgraph id.
    let mut doc = cluster_build(&[OUTER, MEDIUM_SOCKET, LARGE_ENTRANCE])?;
    let bundle = cluster_bundle()?;
    let constants = constants()?;
    let baseline = calculate_build(&doc, &tree, &bundle, &constants, crate::parser())?;
    let baseline_graph = cluster_subgraphs(&doc, &tree, crate::parser());
    doc.items[1].text = item(
        "Large Cluster Jewel",
        &[
            "Adds 8 Passive Skills",
            "Added Small Passive Skills grant: +100 to Strength",
        ],
    );
    let malformed = calculate_build(&doc, &tree, &bundle, &constants, crate::parser())?;
    assert_eq!(malformed.stat("Str"), baseline.stat("Str"));
    let graph = cluster_subgraphs(&doc, &tree, crate::parser());
    assert_eq!(graph.nodes.len(), 8);
    assert_eq!(graph.links[&OUTER], baseline_graph.links[&OUTER]);
    assert!(!graph.links.contains_key(&MEDIUM_ENTRANCE));
    Ok(())
}
