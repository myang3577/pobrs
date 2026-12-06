use pob_core::build_xml::BuildDocument;
use pob_data_gen::tree::{NodeKind, PassiveTreeData, TreeGroup};
use pob_poe1::calc::{ClusterSubgraphs, cluster_subgraphs};

use crate::{Gear, Node, Spec, TestResult, build_xml, item, tree};

const OUTER: u32 = 7960;
const MEDIUM_SOCKET: u32 = 29712;
const OTHER_MEDIUM_SOCKET: u32 = 9408;
const SMALL_SOCKET: u32 = 12613;
const LARGE_ENTRANCE: u32 = 65_568;
const MEDIUM_ENTRANCE: u32 = 65_552;
const SMALL_ENTRANCE: u32 = 65_536;

fn cluster_tree() -> Result<PassiveTreeData, Box<dyn std::error::Error>> {
    let mut tree = tree(&[
        Node(OUTER, "Large Jewel Socket", "jewel_socket", &[]),
        Node(MEDIUM_SOCKET, "Medium Jewel Socket", "jewel_socket", &[]),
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
        });
    }
    Ok(tree)
}

fn cluster_build(nodes: &[u32]) -> Result<BuildDocument, Box<dyn std::error::Error>> {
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

#[test]
fn large_cluster_uses_proxy_geometry_and_scaled_passive_stats() -> TestResult {
    let graph = cluster_subgraphs(&cluster_build(&[OUTER])?, &cluster_tree()?);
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
    let graph = cluster_subgraphs(&doc, &tree);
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
    let cut = cluster_subgraphs(&cluster_build(&[OUTER, SMALL_SOCKET])?, &tree);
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
    );
    assert_eq!(graph, ClusterSubgraphs::default());
    Ok(())
}

#[test]
fn keystone_cluster_mounts_at_the_proxy_origin() -> TestResult {
    let gear = [Gear {
        slot: "Jewel 7960",
        text: item("Large Cluster Jewel", &["Adds Lone Messenger"]),
    }];
    let doc = build_xml(&Spec {
        gear: &gear,
        nodes: &[OUTER],
        tree_xml: r#"<Sockets><Socket nodeId="7960" itemId="1"/></Sockets>"#,
        ..Spec::default()
    })?;
    let graph = cluster_subgraphs(&doc, &cluster_tree()?);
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
