//! Tests for the keystones and the unique items of the poe.ninja filters that match a build.

use pob_core::tree_annotations::TimelessNodeAnnotation;
use pob_data_gen::tree::PassiveTreeData;
use serde_json::{Value, json};

use super::SimilarBuildFilters;
use super::similar_filters_tests::{TestResult, build_with, filters, filters_with, names, tree};
use crate::views::jewel_views::{JewelItemView, TreeJewelSocketView};
use crate::views::tree::nodes::tree_node_view;

/// The test tree with `nodes` (`id`, kind, name) added to it.
fn tree_with(nodes: &[(u32, &str, &str)]) -> Result<PassiveTreeData, Box<dyn std::error::Error>> {
    let mut raw = serde_json::to_value(tree()?)?;
    let list = raw["nodes"].as_array_mut().ok_or("tree without nodes")?;
    let template = list.last().ok_or("tree without nodes")?.clone();
    for &(id, kind, name) in nodes {
        let mut node = template.clone();
        node["id"] = json!(id);
        node["kind"] = json!(kind);
        node["name"] = json!(name);
        node["out_edges"] = Value::Array(Vec::new());
        node["in_edges"] = Value::Array(Vec::new());
        list.push(node);
    }
    Ok(serde_json::from_value(raw)?)
}

#[test]
fn lists_the_allocated_keystones_of_the_tree() -> TestResult {
    let tree = tree_with(&[
        (20, "keystone", "Resolute Technique"),
        (21, "keystone", "Elemental Overload"),
        (22, "notable", "Heart of Oak"),
    ])?;
    let build = build_with(|build| build.allocated_nodes = vec![1, 21, 22])?;
    assert_eq!(
        filters_with(&build, &tree)?.keystones,
        names(&["Elemental Overload"])
    );
    Ok(())
}

#[test]
fn uses_timeless_jewel_keystone_names_and_includes_allocated_cluster_keystones() -> TestResult {
    let tree = tree_with(&[
        (30, "keystone", "Pain Attunement"),
        (31, "keystone", "Zealot's Oath"),
    ])?;
    let cluster_tree = tree_with(&[
        (65_536, "keystone", "Hollow Palm Technique"),
        (65_537, "keystone", "Lone Messenger"),
        (65_538, "notable", "Fettle"),
    ])?;
    let cluster_nodes = [65_536, 65_537, 65_538]
        .into_iter()
        .map(|id| {
            let node = cluster_tree.node(id).ok_or("missing cluster node")?;
            Ok(tree_node_view(&cluster_tree, node, (0.0, 0.0)))
        })
        .collect::<Result<Vec<_>, &str>>()?;
    let build = build_with(|build| {
        build.allocated_nodes = vec![30, 31, 65_536, 65_538];
        build.cluster_graph.nodes = cluster_nodes;
        build.tree_annotations.timeless_nodes = vec![TimelessNodeAnnotation {
            node_id: 30,
            original_name: "Pain Attunement".to_owned(),
            display_name: "Divine Flesh".to_owned(),
            stats: vec!["50% of Elemental Damage taken as Chaos Damage".to_owned()],
            replaced: true,
            jewel_name: "Glorious Vanity".to_owned(),
        }];
    })?;
    assert_eq!(
        filters_with(&build, &tree)?.keystones,
        names(&["Divine Flesh", "Zealot's Oath", "Hollow Palm Technique"])
    );
    // Without game data there is no tree, so only the cluster jewels give keystones.
    assert_eq!(
        SimilarBuildFilters::of(&build, None).keystones,
        names(&["Hollow Palm Technique"])
    );
    Ok(())
}

#[test]
fn lists_the_equipped_uniques_once_and_the_socketed_unique_jewels() -> TestResult {
    let build = build_with(|build| {
        let template = build.items[0].clone();
        let equipped = |id, slot: &str, raw: &str| crate::views::items::ItemView {
            id,
            slot: slot.to_owned(),
            raw: raw.to_owned(),
            ..template.clone()
        };
        build.items = vec![
            equipped(1, "Ring 1", "Rarity: UNIQUE\nVentor's Gamble\nGold Ring"),
            equipped(2, "Ring 2", "Rarity: UNIQUE\nVentor's Gamble\nGold Ring"),
            equipped(4, "Body Armour", "Rarity: RARE\nDoom Shell\nAstral Plate"),
            equipped(5, "Flask 1", "Rarity: UNIQUE\nBottled Faith\nSulphur Flask"),
        ];
        let jewel = |id, raw: &str| JewelItemView {
            id,
            title: String::new(),
            raw: raw.to_owned(),
        };
        build.jewel_items = vec![
            jewel(7, "Rarity: UNIQUE\nWatcher's Eye\nPrismatic Jewel"),
            jewel(8, "Rarity: UNIQUE\nForbidden Flame\nCrimson Jewel"),
        ];
        build.jewel_sockets = vec![TreeJewelSocketView {
            node_id: 8,
            node_name: "Jewel Socket".to_owned(),
            item_id: Some(7),
            item_title: Some("Watcher's Eye".to_owned()),
        }];
    })?;
    assert_eq!(
        filters(&build)?.uniques,
        names(&["Ventor's Gamble", "Bottled Faith", "Watcher's Eye"])
    );
    Ok(())
}
