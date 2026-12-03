//! Integration tests for the `mastery_effects` field of the passive tree bundle.

use pob_data_gen::tree::{NodeKind, PassiveTreeData};

/// Two mastery nodes share effect 10. Node 2 also offers effect 20.
const WITH_MASTERIES: &str = r#"{
  "game": "poe1", "tree_version": "3_30", "upstream_commit": "abc123",
  "classes": [], "groups": [],
  "nodes": [
    {"id": 1, "name": "Life Mastery", "kind": "mastery", "ascendancy_name": null,
     "class_start_index": null, "group_id": 1, "orbit": 0, "orbit_index": 0,
     "out_edges": [], "in_edges": [], "stats": [], "grant_passive_points": 0,
     "mastery_effect_ids": [10]},
    {"id": 2, "name": "Life Mastery", "kind": "mastery", "ascendancy_name": null,
     "class_start_index": null, "group_id": 1, "orbit": 0, "orbit_index": 0,
     "out_edges": [], "in_edges": [], "stats": [], "grant_passive_points": 0,
     "mastery_effect_ids": [10, 20]},
    {"id": 3, "name": "Small", "kind": "normal", "ascendancy_name": null,
     "class_start_index": null, "group_id": 1, "orbit": 0, "orbit_index": 0,
     "out_edges": [], "in_edges": [], "stats": ["+10 to Strength"], "grant_passive_points": 0}
  ],
  "mastery_effects": {
    "10": ["+1 to Maximum Life", "Regenerate 1 Life per second"],
    "20": ["3% increased maximum Life"]
  }
}"#;

fn load(json: &str) -> Result<PassiveTreeData, String> {
    serde_json::from_str(json).map_err(|err| err.to_string())
}

#[test]
fn loads_mastery_effects_and_looks_up_stats() {
    let tree = load(WITH_MASTERIES);
    assert!(tree.is_ok(), "{tree:?}");
    let Ok(tree) = tree else {
        return;
    };
    assert_eq!(tree.count_kind(NodeKind::Mastery), 2);
    assert_eq!(tree.mastery_effects.len(), 2);
    assert_eq!(
        tree.mastery_effect_stats(10),
        Some(
            &[
                "+1 to Maximum Life".to_owned(),
                "Regenerate 1 Life per second".to_owned()
            ][..]
        )
    );
    assert_eq!(
        tree.mastery_effect_stats(20),
        Some(&["3% increased maximum Life".to_owned()][..])
    );
    assert_eq!(tree.mastery_effect_stats(99), None);
}

#[test]
fn mastery_nodes_list_effect_ids_in_upstream_order() {
    let Ok(tree) = load(WITH_MASTERIES) else {
        return;
    };
    assert_eq!(
        tree.node(1).map(|n| n.mastery_effect_ids.clone()),
        Some(vec![10])
    );
    assert_eq!(
        tree.node(2).map(|n| n.mastery_effect_ids.clone()),
        Some(vec![10, 20])
    );
    assert_eq!(tree.node(3).map(|n| n.mastery_effect_ids.len()), Some(0));
}

#[test]
fn bundles_without_mastery_fields_still_load() {
    let legacy = r#"{
      "game": "poe2", "tree_version": "0_5", "upstream_commit": "abc123",
      "classes": [], "groups": [],
      "nodes": [
        {"id": 1, "name": "Small", "kind": "normal", "ascendancy_name": null,
         "class_start_index": null, "group_id": null, "orbit": null, "orbit_index": null,
         "out_edges": [], "in_edges": [], "stats": [], "grant_passive_points": 0}
      ]
    }"#;
    let tree = load(legacy);
    assert!(tree.is_ok(), "{tree:?}");
    let Ok(tree) = tree else {
        return;
    };
    assert!(tree.mastery_effects.is_empty());
    assert_eq!(tree.mastery_effect_stats(10), None);
    assert!(tree.nodes.iter().all(|n| n.mastery_effect_ids.is_empty()));
}

#[test]
fn rejects_node_with_unknown_mastery_effect() {
    let broken = WITH_MASTERIES.replace("[10, 20]", "[10, 77]");
    let err = load(&broken).err().unwrap_or_default();
    assert!(
        err.contains("node 2 offers unknown mastery effect 77"),
        "{err}"
    );
}

#[test]
fn mastery_effects_survive_a_serde_round_trip() {
    let Ok(tree) = load(WITH_MASTERIES) else {
        return;
    };
    let text = serde_json::to_string(&tree).unwrap_or_default();
    assert_eq!(load(&text).ok(), Some(tree));
}
