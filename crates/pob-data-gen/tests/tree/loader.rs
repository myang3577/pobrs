//! The loader and the graph helpers.

use std::fs;

use pob_core::Game;
use pob_data_gen::tree::{NodeKind, PassiveTreeData, TreeAlternateAscendancy};
use pob_fixtures::DesktopFixture;

/// Class start 1 links to 2, and 3 links to 2. Nodes 10 and 11 form a disconnected island.
const FIXTURE: &str = r#"{
  "mastery_effects": {},
  "game": "poe1",
  "tree_version": "3_30",
  "upstream_commit": "abc123",
  "classes": [
    {"id": 0, "name": "Scion", "base_str": 20, "base_dex": 20, "base_int": 20,
     "start_node": 1, "ascendancies": [{"id": "Ascendant", "name": "Ascendant"}]}
  ],
  "groups": [
    {"id": 1, "x": 0.0, "y": 0.0, "orbits": [0], "nodes": [1, 2, 3]},
    {"id": 2, "x": 100.5, "y": -40.25, "orbits": [0, 2], "nodes": [10, 11]}
  ],
  "nodes": [
    {"mastery_effect_ids": [], "unlock_nodes": [], "free_allocate": false, "id": 1, "name": "SCION", "kind": "class_start", "ascendancy_name": null,
     "class_start_index": 0, "group_id": 1, "orbit": 0, "orbit_index": 0,
     "out_edges": [2], "in_edges": [], "stats": [], "grant_passive_points": 0},
    {"mastery_effect_ids": [], "unlock_nodes": [], "free_allocate": false, "id": 2, "name": "Small", "kind": "normal", "ascendancy_name": null,
     "class_start_index": null, "group_id": 1, "orbit": 0, "orbit_index": 0,
     "out_edges": [], "in_edges": [1, 3], "stats": ["+10 to Strength"], "grant_passive_points": 0,
     "multiple_choice_option": true},
    {"mastery_effect_ids": [], "unlock_nodes": [], "free_allocate": false, "id": 3, "name": "Big", "kind": "keystone", "ascendancy_name": null,
     "class_start_index": null, "group_id": 1, "orbit": 0, "orbit_index": 0,
     "out_edges": [2], "in_edges": [], "stats": ["Does a thing"], "grant_passive_points": 0},
    {"mastery_effect_ids": [], "unlock_nodes": [], "free_allocate": false, "id": 10, "name": "Island", "kind": "notable", "ascendancy_name": null,
     "class_start_index": null, "group_id": 2, "orbit": 2, "orbit_index": 1,
     "out_edges": [11], "in_edges": [], "stats": [], "grant_passive_points": 1,
     "recipe": ["AmberOil", "VerdantOil", "AzureOil"]},
    {"mastery_effect_ids": [], "unlock_nodes": [], "free_allocate": false, "id": 11, "name": "Socket", "kind": "jewel_socket", "ascendancy_name": null,
     "class_start_index": null, "group_id": 2, "orbit": 2, "orbit_index": 3,
     "out_edges": [], "in_edges": [10], "stats": [], "grant_passive_points": 0}
  ]
}"#;

fn load(json: &str) -> Result<PassiveTreeData, String> {
    serde_json::from_str(json).map_err(|err| err.to_string())
}

#[test]
fn loads_fixture_and_looks_up_nodes() {
    let tree = load(FIXTURE);
    assert!(tree.is_ok());
    let Ok(tree) = tree else {
        return;
    };
    assert_eq!(tree.game, Game::Poe1);
    assert_eq!(tree.tree_version, "3_30");
    assert_eq!(tree.classes.len(), 1);
    assert_eq!(tree.groups.len(), 2);
    assert_eq!(tree.nodes.len(), 5);
    assert_eq!(tree.count_kind(NodeKind::Keystone), 1);
    assert_eq!(tree.count_kind(NodeKind::JewelSocket), 1);

    let node = tree.node(2);
    assert_eq!(node.map(|n| n.name.as_str()), Some("Small"));
    assert_eq!(
        node.map(|n| n.stats.clone()),
        Some(vec!["+10 to Strength".to_owned()])
    );
    assert!(tree.node(999).is_none());
}

#[test]
fn multiple_choice_option_defaults_to_false_and_round_trips() {
    let Ok(tree) = load(FIXTURE) else {
        return;
    };
    let choice = |tree: &PassiveTreeData, id| tree.node(id).map(|n| n.multiple_choice_option);
    assert_eq!(choice(&tree, 2), Some(true));
    assert_eq!(choice(&tree, 3), Some(false));
    let Ok(json) = serde_json::to_value(&tree.nodes) else {
        return;
    };
    assert_eq!(json[1]["multiple_choice_option"], true);
    assert!(json[2].get("multiple_choice_option").is_none());
}

#[test]
fn recipe_defaults_to_empty_and_round_trips() -> Result<(), String> {
    let tree = load(FIXTURE)?;
    assert_eq!(
        tree.node(10).map(|node| node.recipe.as_slice()),
        Some(
            &[
                "AmberOil".to_owned(),
                "VerdantOil".to_owned(),
                "AzureOil".to_owned(),
            ][..]
        )
    );
    assert_eq!(
        tree.node(3).map(|node| node.recipe.as_slice()),
        Some(&[][..])
    );

    let json = serde_json::to_value(&tree.nodes).map_err(|err| err.to_string())?;
    assert_eq!(
        json[3]["recipe"],
        serde_json::json!(["AmberOil", "VerdantOil", "AzureOil"])
    );
    assert!(json[2].get("recipe").is_none());
    Ok(())
}

#[test]
fn tooltip_text_defaults_to_empty_and_unlock_nodes_round_trip() -> Result<(), String> {
    let legacy = load(FIXTURE)?;
    let node = legacy.node(3).ok_or("missing node 3")?;
    assert_eq!(node.reminder_text, [] as [String; 0]);
    assert_eq!(node.flavor_text, [] as [String; 0]);
    assert_eq!(node.unlock_nodes, [] as [u32; 0]);
    let json = serde_json::to_value(node).map_err(|err| err.to_string())?;
    assert!(json.get("reminder_text").is_none());
    assert!(json.get("flavour_text").is_none());

    let with_text = FIXTURE
        .replace(
            r#""unlock_nodes": [], "free_allocate": false, "id": 3,"#,
            r#""unlock_nodes": [5571], "free_allocate": false, "id": 3,"#,
        )
        .replace(
            r#""stats": ["Does a thing"], "grant_passive_points": 0}"#,
            r#""stats": ["Does a thing"], "grant_passive_points": 0,
         "reminder_text": ["(Recently refers to the past 4 seconds)"],
         "flavour_text": ["Why should I dodge blows", "that I do not fear?"]}"#,
        );
    let tree = load(&with_text)?;
    let node = tree.node(3).ok_or("missing node 3")?;
    assert_eq!(
        node.reminder_text,
        ["(Recently refers to the past 4 seconds)"]
    );
    assert_eq!(
        node.flavor_text,
        ["Why should I dodge blows", "that I do not fear?"]
    );
    assert_eq!(node.unlock_nodes, [5571]);
    let json = serde_json::to_value(node).map_err(|err| err.to_string())?;
    assert_eq!(
        json["flavour_text"],
        serde_json::json!(["Why should I dodge blows", "that I do not fear?"])
    );
    assert_eq!(json["unlock_nodes"], serde_json::json!([5571]));
    Ok(())
}

#[test]
fn alternate_ascendancies_default_to_empty_and_round_trip() -> Result<(), String> {
    let base = load(FIXTURE)?;
    assert_eq!(
        base.alternate_ascendancies,
        Vec::<TreeAlternateAscendancy>::new()
    );
    assert!(base.alternate_ascendancy(5).is_none());
    let json = serde_json::to_value(&base).map_err(|err| err.to_string())?;
    assert!(json.get("alternate_ascendancies").is_none());

    // A bloodline can lack a start node.
    let mut raw: serde_json::Value = serde_json::from_str(FIXTURE).map_err(|e| e.to_string())?;
    raw["alternate_ascendancies"] = serde_json::json!([
        {"id": 5, "upstream_id": "Oshabi", "name": "Oshabi Bloodline", "start_node": 11},
        {"id": 7, "upstream_id": "Farrul", "name": "Farrul Bloodline", "start_node": null}
    ]);
    let tree: PassiveTreeData = serde_json::from_value(raw).map_err(|e| e.to_string())?;
    assert_eq!(
        tree.alternate_ascendancy(5),
        Some(&TreeAlternateAscendancy {
            id: 5,
            upstream_id: "Oshabi".to_owned(),
            name: "Oshabi Bloodline".to_owned(),
            start_node: Some(11),
        })
    );
    assert_eq!(
        tree.alternate_ascendancy(7).map(|asc| asc.start_node),
        Some(None)
    );
    assert!(tree.alternate_ascendancy(6).is_none());

    let json = serde_json::to_value(&tree).map_err(|err| err.to_string())?;
    assert_eq!(json["alternate_ascendancies"][0]["upstream_id"], "Oshabi");
    let reloaded: PassiveTreeData = serde_json::from_value(json).map_err(|e| e.to_string())?;
    assert_eq!(reloaded, tree);
    Ok(())
}

/// A bloodline is legacy by its `upstream_id`, not by its display name.
#[test]
fn legacy_bloodlines_are_keyed_by_upstream_id() {
    let bloodline = |upstream_id: &str, name: &str| TreeAlternateAscendancy {
        id: 1,
        upstream_id: upstream_id.to_owned(),
        name: name.to_owned(),
        start_node: None,
    };
    assert!(bloodline("Warden", "Warden of the Maji").is_legacy());
    assert!(bloodline("Primalist", "Wildwood Primalist").is_legacy());
    assert!(!bloodline("Oshabi", "Warden").is_legacy());
    assert!(!bloodline("KingInTheMists", "Nameless Bloodline").is_legacy());
}

#[test]
fn neighbors_are_undirected_and_deduplicated() {
    let Ok(tree) = load(FIXTURE) else {
        return;
    };
    assert_eq!(tree.neighbors(1), vec![2]);
    assert_eq!(tree.neighbors(2), vec![1, 3]);
    assert_eq!(tree.neighbors(3), vec![2]);
    assert_eq!(tree.neighbors(11), vec![10]);
    assert_eq!(tree.neighbors(999), [] as [u32; 0]);
}

#[test]
fn validate_allocated_separates_connected_and_island_nodes() {
    let Ok(tree) = load(FIXTURE) else {
        return;
    };
    assert_eq!(tree.validate_allocated(1, &[3, 2, 10, 11]), vec![2, 3]);
    assert_eq!(tree.validate_allocated(1, &[3, 10]), [] as [u32; 0]);
    assert_eq!(tree.validate_allocated(1, &[1, 2]), vec![1, 2]);
    assert_eq!(tree.validate_allocated(1, &[10, 11]), [] as [u32; 0]);
    assert_eq!(tree.validate_allocated(999, &[2]), [] as [u32; 0]);
}

#[test]
fn main_tree_nodes_do_not_lead_into_an_ascendancy() -> Result<(), String> {
    let mut tree = load(FIXTURE)?;
    tree.nodes[2].ascendancy_name = Some("Ascendant".to_owned());
    // Node 3 is an ascendancy node that links out to node 2, like `Path of the Sorceress`.
    assert_eq!(tree.validate_allocated(1, &[2, 3]), [2]);
    assert_eq!(tree.validate_allocated_from_roots(&[3], &[2]), [2]);
    Ok(())
}

#[test]
fn supplied_neighbors_replace_the_base_edge_between_cluster_sockets() -> Result<(), String> {
    let mut tree = load(FIXTURE)?;
    tree.nodes[3].kind = NodeKind::JewelSocket;
    let neighbors = |id| -> &'static [u32] {
        match id {
            10 | 11 => &[65_568],
            65_568 => &[10, 11],
            _ => &[],
        }
    };
    assert_eq!(tree.validate_allocated_from_roots(&[10], &[11]), [11]);
    let reachable = |allocated| {
        tree.validate_allocated_from_roots_with(&[10], allocated, |id| {
            neighbors(id).iter().copied()
        })
    };
    assert_eq!(reachable(&[11, 65_568]), [11, 65_568]);
    assert_eq!(reachable(&[11]), [] as [u32; 0]);
    Ok(())
}

#[test]
fn supplied_neighbors_follow_cycles_and_stop_at_masteries_and_other_class_starts()
-> Result<(), String> {
    let mut tree = load(FIXTURE)?;
    tree.nodes[2].kind = NodeKind::Mastery;
    tree.nodes[3].kind = NodeKind::ClassStart;
    let neighbors = |id| match id {
        1 => vec![65_568],
        65_568 => vec![1, 65_569, 65_570],
        65_569 => vec![3, 65_568, 65_570],
        65_570 => vec![10, 65_568, 65_569],
        3 => vec![65_569, 65_571],
        10 => vec![11, 65_570],
        _ => Vec::new(),
    };
    let allocated = &[65_571, 65_570, 11, 65_569, 10, 3, 65_568];
    assert_eq!(
        tree.validate_allocated_from_roots_with(&[1], allocated, neighbors),
        [3, 10, 65_568, 65_569, 65_570],
    );
    assert_eq!(
        tree.validate_allocated_from_roots_with(&[1, 10], allocated, neighbors),
        [3, 10, 11, 65_568, 65_569, 65_570],
    );
    Ok(())
}

#[test]
fn rejects_duplicate_ids_and_unknown_edges() {
    let duplicate = FIXTURE.replace("\"id\": 11,", "\"id\": 10,");
    let err = load(&duplicate).err().unwrap_or_default();
    assert!(err.contains("duplicate node id 10"), "{err}");

    let dangling = FIXTURE.replace("\"out_edges\": [11]", "\"out_edges\": [77]");
    let err = load(&dangling).err().unwrap_or_default();
    assert!(err.contains("unknown node 77"), "{err}");
}

#[test]
fn from_path_reports_read_and_parse_errors() -> Result<(), Box<dyn std::error::Error>> {
    let temp = DesktopFixture::new("tree_loader")?;
    let dir = temp.root();
    let good = dir.join("tree-loader-good.json");
    fs::write(&good, FIXTURE)?;
    assert!(PassiveTreeData::from_path(&good).is_ok());

    let bad = dir.join("tree-loader-bad.json");
    fs::write(&bad, "{")?;
    assert!(PassiveTreeData::from_path(&bad).is_err());
    assert!(PassiveTreeData::from_path(&dir.join("missing.json")).is_err());
    Ok(())
}

#[test]
fn visual_fields_default_to_none_and_round_trip_when_present() -> Result<(), String> {
    let legacy = load(FIXTURE)?;
    assert_eq!(legacy.groups[0].background, None);
    assert_eq!(legacy.classes[0].background, None);
    assert_eq!(legacy.classes[0].ascendancies[0].background, None);
    assert_eq!(legacy.nodes[0].icon, None);
    assert_eq!(legacy.nodes[0].inactive_icon, None);
    assert_eq!(legacy.nodes[0].active_icon, None);
    assert_eq!(legacy.nodes[0].active_effect_image, None);

    let with_visuals = r#"{
      "mastery_effects": {},
      "game": "poe2",
      "tree_version": "0_5",
      "upstream_commit": "test",
      "classes": [{
        "id": 8,
        "name": "Monk",
        "base_str": 7,
        "base_dex": 11,
        "base_int": 11,
        "start_node": 1,
        "background": { "x": 0.0, "y": 0.0, "width": 1500.0, "height": 1500.0, "image": "ClassesMonk" },
        "ascendancies": [{
          "id": "Invoker",
          "name": "Invoker",
          "background": { "x": 13476.5, "y": -7731.4, "width": 1500.0, "height": 1500.0, "image": "ClassesInvoker" }
        }]
      }],
      "groups": [{
        "id": 1,
        "x": 10.0,
        "y": 20.0,
        "orbits": [0],
        "nodes": [1],
        "background": { "image": "PSGroupBackground3", "is_half_image": true }
      }],
      "nodes": [{
        "mastery_effect_ids": [], "unlock_nodes": [], "free_allocate": false,
        "id": 1,
        "name": "Start",
        "kind": "class_start",
        "ascendancy_name": null,
        "class_start_index": null,
        "group_id": 1,
        "orbit": 0,
        "orbit_index": 0,
        "out_edges": [],
        "in_edges": [],
        "stats": [],
        "grant_passive_points": 0,
        "icon": "Art/2DArt/SkillIcons/passives/Test.dds",
        "inactive_icon": "Art/2DArt/SkillIcons/passives/Inactive.png",
        "active_icon": "Art/2DArt/SkillIcons/passives/Active.png",
        "active_effect_image": "Art/2DArt/UIImages/MasteryPattern.png"
      }]
    }"#;
    let parsed = load(with_visuals)?;
    let group_bg = parsed.groups[0]
        .background
        .as_ref()
        .ok_or("missing group background")?;
    assert_eq!(group_bg.image, "PSGroupBackground3");
    assert!(group_bg.is_half_image);
    let asc_bg = parsed.classes[0].ascendancies[0]
        .background
        .as_ref()
        .ok_or("missing ascendancy background")?;
    assert_eq!(asc_bg.image, "ClassesInvoker");
    assert!((asc_bg.width - 1500.0).abs() < f64::EPSILON);
    assert_eq!(
        parsed.nodes[0].icon.as_deref(),
        Some("Art/2DArt/SkillIcons/passives/Test.dds")
    );
    assert_eq!(
        parsed.nodes[0].active_effect_image.as_deref(),
        Some("Art/2DArt/UIImages/MasteryPattern.png")
    );
    Ok(())
}
