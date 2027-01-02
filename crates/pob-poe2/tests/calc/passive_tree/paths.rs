//! Allocated passive nodes without a path to a start node, which a load unallocates
//! (`PassiveSpec:BuildAllDependsAndPaths`).

use std::collections::BTreeSet;

use pob_core::build_xml::BuildDocument;
use pob_data_gen::game_data::GameDataBundle;
use pob_data_gen::tree::PassiveTreeData;
use pob_poe2::calc::disconnected_nodes;
use serde_json::{Value, json};

use crate::common::builders::sorceress_class;

/// One node of the test tree: `(id, name, kind, links, x)`. Each node has a group of its own at
/// `x`. Node 1 is the Sorceress start, node 2 a jewel socket at the origin.
type TestNode = (u32, &'static str, &'static str, &'static [u32], f64);

const START: TestNode = (1, "Start", "class_start", &[2, 3], 0.0);
const SOCKET: TestNode = (2, "Jewel Socket", "jewel_socket", &[], 0.0);

fn tree(nodes: &[TestNode], extra: &[Value]) -> Result<PassiveTreeData, String> {
    let mut groups = Vec::new();
    let mut tree_nodes = Vec::new();
    for &(id, name, kind, links, x) in [START, SOCKET].iter().chain(nodes) {
        groups.push(json!({"id": id, "x": x, "y": 0.0, "orbits": [0], "nodes": [id]}));
        let linked_from: Vec<u32> = [START, SOCKET]
            .iter()
            .chain(nodes)
            .filter(|other| other.3.contains(&id))
            .map(|other| other.0)
            .collect();
        tree_nodes.push(json!({
            "mastery_effect_ids": [], "unlock_nodes": [], "free_allocate": false,
            "id": id, "name": name, "kind": kind, "stats": [], "grant_passive_points": 0,
            "out_edges": links, "in_edges": linked_from,
            "group_id": id, "orbit": 0, "orbit_index": 0
        }));
    }
    tree_nodes.extend_from_slice(extra);
    serde_json::from_value(json!({
        "mastery_effects": {}, "game": "poe2", "tree_version": "0_5", "upstream_commit": "t",
        "groups": groups, "nodes": tree_nodes,
        "classes": [
            sorceress_class(),
            {"id": 6, "name": "Warrior", "start_node": 40, "ascendancies": [],
             "base_str": 15, "base_dex": 7, "base_int": 7}
        ]
    }))
    .map_err(|e| e.to_string())
}

fn data() -> Result<GameDataBundle, String> {
    serde_json::from_value(pob_fixtures::complete_game_data(
        json!({"game": "poe2", "upstream_commit": "t"}),
    ))
    .map_err(|e| e.to_string())
}

/// A Sorceress build with `nodes` allocated, the `spec` children, and a jewel with `lines` in
/// socket 2.
fn build(nodes: &str, spec: &str, lines: &str) -> Result<BuildDocument, String> {
    let xml = format!(
        r#"<PathOfBuilding2><Build level="1" className="Sorceress"/>
        <Tree activeSpec="1"><Spec classId="7" nodes="{nodes}">{spec}
        <Sockets><Socket itemId="1" nodeId="2"/></Sockets></Spec></Tree>
        <Items><Item id="1">Rarity: UNIQUE
Test Jewel
Diamond
Radius: Small
{lines}</Item></Items></PathOfBuilding2>"#
    );
    BuildDocument::parse(&xml).map_err(|e| e.to_string())
}

fn disconnected(tree: &PassiveTreeData, doc: &BuildDocument) -> Result<Vec<u32>, String> {
    disconnected_from(tree, doc, &[1])
}

/// The nodes of `doc` without a path to one of the nodes `starts`.
fn disconnected_from(
    tree: &PassiveTreeData,
    doc: &BuildDocument,
    starts: &[u32],
) -> Result<Vec<u32>, String> {
    let spec = doc.specs.first().ok_or("no spec")?;
    let data = data()?;
    let parser = pob_poe2::mod_parser::ModParser::from_tree(
        &data,
        tree,
        pob_fixtures::cached_poe2_constants(),
    );
    let removed: BTreeSet<u32> = disconnected_nodes(doc, spec, (tree, &data, &parser), starts);
    Ok(removed.into_iter().collect())
}

#[test]
fn nodes_without_a_path_to_the_start_are_disconnected() -> Result<(), String> {
    // 1 - 3 - 4, and 5 - 6 with no link to the tree.
    let tree = tree(
        &[
            (3, "Linked", "normal", &[4], 100.0),
            (4, "Linked", "normal", &[], 200.0),
            (5, "Alone", "normal", &[6], 5000.0),
            (6, "Alone", "normal", &[], 5100.0),
        ],
        &[],
    )?;
    let doc = build("1,3,4,5,6,99", "", "")?;
    // Node 99 is not in the tree, and stays.
    assert_eq!(disconnected(&tree, &doc)?, [5, 6]);
    Ok(())
}

#[test]
fn a_main_node_has_no_path_through_a_weapon_set_node() -> Result<(), String> {
    // 1 - 3 (Set 1) - 4.
    let tree = tree(
        &[
            (3, "Set", "normal", &[4], 100.0),
            (4, "Behind", "normal", &[], 200.0),
        ],
        &[],
    )?;
    let main = build("1,3,4", r#"<WeaponSet1 nodes="3"/>"#, "")?;
    assert_eq!(disconnected(&tree, &main)?, [4]);
    let same_set = build("1,3,4", r#"<WeaponSet1 nodes="3,4"/>"#, "")?;
    assert_eq!(disconnected(&tree, &same_set)?, Vec::<u32>::new());
    Ok(())
}

#[test]
fn a_jewel_keeps_the_nodes_in_its_radius_but_not_the_nodes_linked_to_them() -> Result<(), String> {
    // Socket 2 at the origin, linked to the start. Small reaches 840: node 7 is inside, node 8,
    // linked only to node 7, is outside.
    let tree = tree(
        &[
            (3, "Socket Path", "normal", &[2], 100.0),
            (7, "Inside", "normal", &[8], 500.0),
            (8, "Outside", "normal", &[], 900.0),
        ],
        &[],
    )?;
    let nodes = "1,2,3,7,8";
    let line = "Passives in Radius can be Allocated without being connected to your tree";
    assert_eq!(disconnected(&tree, &build(nodes, "", "")?)?, [7, 8]);
    assert_eq!(disconnected(&tree, &build(nodes, "", line)?)?, [8]);
    // The socket must be allocated.
    assert_eq!(disconnected(&tree, &build("1,3,7,8", "", line)?)?, [7, 8]);
    Ok(())
}

#[test]
fn from_nothing_keeps_the_nodes_in_the_radius_of_the_keystone() -> Result<(), String> {
    // Vaal Pact at 3000 is not allocated. Node 7 is in its Small radius, node 8 is not.
    let tree = tree(
        &[
            (3, "Socket Path", "normal", &[2], 100.0),
            (10, "Vaal Pact", "keystone", &[], 3000.0),
            (7, "Inside", "normal", &[8], 3500.0),
            (8, "Outside", "normal", &[], 3900.0),
        ],
        &[],
    )?;
    let line =
        "Passives in Radius of Vaal Pact can be Allocated\nwithout being connected to your tree";
    let doc = build("1,2,3,7,8", "", line)?;
    assert_eq!(disconnected(&tree, &doc)?, [8]);
    Ok(())
}

#[test]
fn a_node_can_open_the_starting_point_of_another_class() -> Result<(), String> {
    // 1 - 3 (allows the Warrior start), and the Warrior start 40 - 41.
    let mut nodes = warrior_start();
    nodes.push(json!({
        "mastery_effect_ids": [], "unlock_nodes": [], "free_allocate": false,
        "id": 3, "name": "Opener", "kind": "notable", "grant_passive_points": 0,
        "stats": ["Can Allocate Passive Skills from the Warrior's starting point"],
        "out_edges": [], "in_edges": [1],
    }));
    let tree = tree(&[], &nodes)?;
    assert_eq!(disconnected(&tree, &build("1,41", "", "")?)?, [41]);
    assert_eq!(
        disconnected(&tree, &build("1,3,41", "", "")?)?,
        Vec::<u32>::new()
    );
    Ok(())
}

/// Nodes of the Warrior start 40 - 41, which no node of the Sorceress tree links to.
fn warrior_start() -> Vec<Value> {
    let warrior = |id: u32, kind: &str, links: &[u32], from: &[u32]| {
        json!({
            "mastery_effect_ids": [], "unlock_nodes": [], "free_allocate": false,
            "id": id, "name": "Warrior", "kind": kind, "stats": [], "grant_passive_points": 0,
            "out_edges": links, "in_edges": from,
        })
    };
    vec![
        warrior(40, "class_start", &[41], &[]),
        warrior(41, "normal", &[], &[40]),
    ]
}

#[test]
fn a_jewel_can_open_the_starting_point_of_another_class() -> Result<(), String> {
    // Split Personality in socket 2, which links to the start through node 3.
    let tree = tree(
        &[(3, "Socket Path", "normal", &[2], 100.0)],
        &warrior_start(),
    )?;
    let line = "Can Allocate Passive Skills from the Warrior's starting point";
    assert_eq!(
        disconnected(&tree, &build("1,2,3,41", "", line)?)?,
        Vec::<u32>::new()
    );
    // The socket must be allocated.
    assert_eq!(disconnected(&tree, &build("1,3,41", "", line)?)?, [41]);
    Ok(())
}

#[test]
fn entwined_realities_keeps_the_nodes_in_medium_radius_of_an_allocated_keystone()
-> Result<(), String> {
    // Entwined Realities (3) is an Oracle node after the Oracle start 4. The start links to Vaal
    // Pact (10) at 3000. Medium reaches 966: node 7 is inside, node 8 is not.
    let oracle_start = json!({
        "mastery_effect_ids": [], "unlock_nodes": [], "free_allocate": false,
        "id": 4, "name": "Oracle", "kind": "ascendancy_start", "ascendancy_name": "Oracle",
        "stats": [], "grant_passive_points": 0, "out_edges": [3], "in_edges": [],
    });
    let mut entwined = json!({
        "mastery_effect_ids": [], "unlock_nodes": [], "free_allocate": false,
        "id": 3, "name": "Entwined Realities", "kind": "notable", "ascendancy_name": "Oracle",
        "stats": ["Non-Keystone Passive Skills in Medium Radius of allocated Keystone Passive \
                   Skills can be allocated without being connected to your tree"],
        "grant_passive_points": 0, "out_edges": [], "in_edges": [4],
    });
    let oracle_tree = |entwined: &Value| {
        tree(
            &[
                (9, "Keystone Path", "normal", &[1, 10], 100.0),
                (10, "Vaal Pact", "keystone", &[], 3000.0),
                (7, "Inside", "normal", &[8], 3900.0),
                (8, "Outside", "notable", &[], 4000.0),
            ],
            &[oracle_start.clone(), entwined.clone()],
        )
    };
    let disconnected = |tree: &PassiveTreeData, nodes: &str| -> Result<Vec<u32>, String> {
        disconnected_from(tree, &build(nodes, "", "")?, &[1, 4])
    };
    let with_oracle = oracle_tree(&entwined)?;
    assert_eq!(disconnected(&with_oracle, "1,4,3,9,10,7,8")?, [8]);
    assert_eq!(disconnected(&with_oracle, "1,4,3,7,8")?, [7, 8]);
    assert_eq!(disconnected(&with_oracle, "1,4,9,10,7,8")?, [7, 8]);
    // Only an ascendancy node gives the exception.
    entwined["ascendancy_name"] = Value::Null;
    let without_oracle = oracle_tree(&entwined)?;
    assert_eq!(disconnected(&without_oracle, "1,4,3,9,10,7,8")?, [7, 8]);
    Ok(())
}

#[test]
fn a_node_with_an_unmet_unlock_constraint_connects_no_other_node() -> Result<(), String> {
    // 1 - 3 (Lunaris), and 5 (Aspect, which needs 3, 4, and 6) links 3, 4, and 6.
    let mut tree = tree(
        &[
            (3, "Lunaris", "notable", &[5], 100.0),
            (4, "Solaris", "notable", &[], 300.0),
            (5, "Aspect", "notable", &[4, 6], 200.0),
            (6, "Viridi", "notable", &[], 300.0),
        ],
        &[],
    )?;
    for node in &mut tree.nodes {
        if node.id == 5 {
            node.unlock_nodes = vec![3, 4, 6];
        }
    }
    let all = build("1,3,4,5,6", "", "")?;
    assert_eq!(disconnected(&tree, &all)?, Vec::<u32>::new());
    // Without Viridi, Aspect cannot connect Solaris, and goes with it.
    let locked = build("1,3,4,5", "", "")?;
    assert_eq!(disconnected(&tree, &locked)?, [4, 5]);
    Ok(())
}

#[test]
fn a_node_without_a_path_goes_with_the_nodes_that_it_unlocks_and_the_nodes_behind_them()
-> Result<(), String> {
    // 1 - 3 (needs 5) - 4, and 5 has no link to the tree.
    let mut tree = tree(
        &[
            (3, "Unlocked", "normal", &[4], 100.0),
            (4, "Behind", "normal", &[], 200.0),
            (5, "The Unseen Path", "notable", &[], 5000.0),
        ],
        &[],
    )?;
    for node in &mut tree.nodes {
        if node.id == 3 {
            node.unlock_nodes = vec![5];
        }
    }
    assert_eq!(disconnected(&tree, &build("1,3,4,5", "", "")?)?, [3, 4, 5]);
    Ok(())
}
