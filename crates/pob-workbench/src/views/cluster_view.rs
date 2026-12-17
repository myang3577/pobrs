//! Positioned `PoE` 1 cluster jewel subgraphs for the active build.

use std::collections::{BTreeMap, HashMap};

use pob_app::{ClusterNode, GameBundle, cluster_subgraphs};
use pob_core::Game;
use pob_core::build_xml::BuildDocument;
use pob_data_gen::tree::{PassiveTreeData, TreeGroup, TreeNode, node_position};
use serde::Serialize;

use super::passive_nodes::{TreeNodeView, add_text_tooltips};

/// Build-specific cluster jewel nodes and edges for the active `PoE` 1 spec.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct ClusterGraphView {
    /// Positioned nodes of every mounted cluster jewel (empty for `PoE` 2).
    pub nodes: Vec<TreeNodeView>,
    /// Deduplicated straight edges `[from_id, to_id]`, including outer socket links.
    pub edges: Vec<[u32; 2]>,
}

fn temporary_tree_node(node: &ClusterNode) -> TreeNode {
    TreeNode {
        id: node.id,
        name: node.name.clone(),
        kind: node.kind,
        ascendancy_name: None,
        class_start_index: None,
        group_id: Some(node.group_id),
        orbit: Some(node.orbit),
        orbit_index: Some(node.orbit_index),
        out_edges: Vec::new(),
        in_edges: Vec::new(),
        stats: Vec::new(),
        grant_passive_points: 0,
        mastery_effect_ids: Vec::new(),
        multiple_choice_option: false,
        contain_jewel_socket: false,
        options: BTreeMap::new(),
        variants: Vec::new(),
        variant_requirement: None,
        recipe: Vec::new(),
        icon: None,
        inactive_icon: None,
        active_icon: None,
        active_effect_image: None,
        node_overlay: None,
        connection_art: None,
        reminder_text: Vec::new(),
        flavour_text: Vec::new(),
        unlock_nodes: Vec::new(),
        unlock_ascendancy: None,
        string_id: None,
        free_allocate: false,
    }
}

/// Builds the positioned cluster subgraph view for `doc` and `tree`.
#[must_use]
pub(crate) fn cluster_graph_view(
    doc: &BuildDocument,
    tree: Option<&PassiveTreeData>,
    bundle: Option<&GameBundle>,
) -> ClusterGraphView {
    let Some(tree) = tree else {
        return ClusterGraphView::default();
    };
    if doc.game != Game::Poe1 || tree.game != Game::Poe1 {
        return ClusterGraphView::default();
    }
    let subgraphs = cluster_subgraphs(doc, tree);
    if subgraphs.nodes.is_empty() {
        return ClusterGraphView::default();
    }
    let groups: HashMap<u32, &TreeGroup> = tree.groups.iter().map(|g| (g.id, g)).collect();
    let mut nodes: Vec<TreeNodeView> = subgraphs
        .nodes
        .iter()
        .filter_map(|cn| {
            let group = groups.get(&cn.group_id)?;
            let temp = temporary_tree_node(cn);
            let (x, y) = node_position(tree.game, group, &temp);
            Some(TreeNodeView {
                id: cn.id,
                name: cn.name.clone(),
                x,
                y,
                kind: cn.kind.into(),
                ascendancy: false,
                ascendancy_name: None,
                stats: cn.stats.clone(),
                unsupported_lines: Vec::new(),
                granted_skills: Vec::new(),
                mastery_effects: Vec::new(),
                recipe: Vec::new(),
                icon: cn.icon.clone(),
                inactive_icon: None,
                active_icon: None,
                active_effect_image: None,
                node_overlay: None,
                connection_art: None,
                reminder_text: Vec::new(),
                flavour_text: Vec::new(),
                unlock_ascendancy: None,
                unlock_nodes: Vec::new(),
                choice: None,
                is_expansion_socket: false,
                contain_jewel_socket: false,
                variant_requirement: None,
            })
        })
        .collect();
    if let Some(bundle) = bundle {
        add_text_tooltips(&mut nodes, bundle);
    }
    let mut edges: Vec<[u32; 2]> = subgraphs
        .links
        .iter()
        .flat_map(|(&from, neighbors)| {
            neighbors
                .iter()
                .map(move |&to| [from.min(to), from.max(to)])
        })
        .collect();
    edges.sort_unstable();
    edges.dedup();
    ClusterGraphView { nodes, edges }
}

#[cfg(test)]
mod tests {
    use serde_json::{Value, json};

    use super::*;

    type TestResult = Result<(), Box<dyn std::error::Error>>;

    fn test_node(id: u32, name: &str, kind: &str, orbit: Option<u32>, out: &[u32]) -> Value {
        json!({
            "mastery_effect_ids": [], "unlock_nodes": [], "free_allocate": false,
            "id": id, "name": name, "kind": kind, "ascendancy_name": null,
            "class_start_index": null, "group_id": 7, "orbit": orbit,
            "orbit_index": orbit.map(|_| 0), "out_edges": out, "in_edges": [],
            "stats": [], "grant_passive_points": 0
        })
    }

    #[test]
    fn emits_positioned_cluster_nodes_and_edges_for_poe1_and_empty_for_poe2() -> TestResult {
        let tree: PassiveTreeData = serde_json::from_value(json!({
            "mastery_effects": {},
            "game": "poe1", "tree_version": "3_30", "upstream_commit": "test",
            "classes": [{"id": 1, "name": "Marauder", "base_str": 20, "base_dex": 10,
                         "base_int": 10, "start_node": 1, "ascendancies": []}],
            "groups": [{"id": 7, "x": 100.0, "y": 200.0, "orbits": [0, 1, 2, 3], "nodes": [28650]}],
            "nodes": [
                test_node(1, "Start", "class_start", Some(0), &[2491]),
                test_node(2491, "Large Socket", "jewel_socket", Some(1), &[]),
                json!({
                    "mastery_effect_ids": [], "unlock_nodes": [], "free_allocate": false,
                    "id": 10532, "name": "Medium Socket", "kind": "jewel_socket",
                    "ascendancy_name": null, "class_start_index": null, "group_id": 7,
                    "orbit": 2, "orbit_index": 0, "out_edges": [], "in_edges": [],
                    "stats": [], "grant_passive_points": 0,
                    "icon": "Art/2DArt/SkillIcons/passives/jewel.png"
                }),
                json!({
                    "mastery_effect_ids": [], "unlock_nodes": [], "free_allocate": false,
                    "id": 40001, "name": "Feed the Fury", "kind": "notable",
                    "ascendancy_name": null, "class_start_index": null, "group_id": null,
                    "orbit": null, "orbit_index": null, "out_edges": [], "in_edges": [],
                    "stats": ["+10 to Maximum Life"], "grant_passive_points": 0,
                    "icon": "Art/2DArt/SkillIcons/passives/notable.png"
                }),
                test_node(28650, "Position Proxy", "normal", None, &[])
            ]
        }))?;
        let doc = BuildDocument::parse(
            "<PathOfBuilding><Build level=\"40\" className=\"Marauder\"/>\
             <Tree activeSpec=\"1\"><Spec treeVersion=\"3_30\" classId=\"1\" nodes=\"1,2491\">\
             <Sockets><Socket nodeId=\"2491\" itemId=\"1\"/></Sockets></Spec></Tree>\
             <Items activeItemSet=\"1\"><Item id=\"1\">Rarity: RARE\nTest\nLarge Cluster Jewel\n\
             Implicits: 0\nAdds 8 Passive Skills\n2 Added Passive Skills are Jewel Sockets\n\
             Added Small Passive Skills grant: +10 to Maximum Life\n\
             1 Added Passive Skill is Feed the Fury</Item>\
             <ItemSet id=\"1\"/></Items></PathOfBuilding>",
        )?;

        let view = cluster_graph_view(&doc, Some(&tree), None);
        assert_ne!(view.nodes, Vec::new());
        assert!(view.edges.iter().any(|&[a, b]| a == 2491 || b == 2491));
        assert!(view.nodes.iter().any(|n| {
            n.name == "Feed the Fury"
                && n.icon.as_deref() == Some("Art/2DArt/SkillIcons/passives/notable.png")
        }));
        assert!(view.nodes.iter().any(|n| {
            n.id == 10532 && n.icon.as_deref() == Some("Art/2DArt/SkillIcons/passives/jewel.png")
        }));

        let poe2_doc = BuildDocument::parse(
            "<PathOfBuilding2><Build level=\"10\" className=\"Sorceress\"/>\
             <Tree activeSpec=\"1\"><Spec classId=\"1\" nodes=\"1\"/></Tree></PathOfBuilding2>",
        )?;
        assert_eq!(
            cluster_graph_view(&poe2_doc, Some(&tree), None),
            ClusterGraphView::default()
        );
        Ok(())
    }
}
