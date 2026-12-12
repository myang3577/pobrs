//! Tests for `PoE` 1 Cluster Jewel catalog, rollable affix queries, crafting, and subgraph eval.

use pob_core::Game;
use pob_data_gen::tree::NodeKind;
use pob_poe1::calc::cluster_subgraphs;
use serde_json::{Value, json};

use super::super::tests::TestResult;
use crate::evaluate::active_spec;
use crate::state::passive::cluster_tests::{CLUSTER_XML, cluster_bundle, mounted_entrance};
use crate::{
    AffixType, AppError, AppState, ClusterJewelCraftSpec, evaluate_build,
    item_craft_state_with_data,
};

fn cluster_game_data() -> (Value, Value) {
    let clusters = json!([
        {"base_name": "Small Cluster Jewel", "size": "Small", "min_nodes": 2, "max_nodes": 3,
         "max_notables": 1, "max_sockets": 0,
         "skills": [
             {"id": "affliction_maximum_life", "name": "Life",
              "tag": "affliction_maximum_life", "stats": ["4% increased maximum Life"],
              "enchant": ["Added Small Passive Skills grant: 4% increased maximum Life"]},
             {"id": "affliction_strength", "name": "Strength",
              "tag": "affliction_strength", "stats": ["+10 to Strength"],
              "enchant": ["Added Small Passive Skills grant: +10 to Strength"]}
         ]},
        {"base_name": "Medium Cluster Jewel", "size": "Medium", "min_nodes": 4, "max_nodes": 6,
         "max_notables": 2, "max_sockets": 1,
         "skills": [
             {"id": "affliction_area_damage", "name": "Area Damage",
              "tag": "affliction_area_damage", "stats": ["10% increased Area Damage"],
              "enchant": ["Added Small Passive Skills grant: 10% increased Area Damage"]}
         ]},
        {"base_name": "Large Cluster Jewel", "size": "Large", "min_nodes": 8, "max_nodes": 12,
         "max_notables": 3, "max_sockets": 2,
         "skills": [
             {"id": "affliction_physical_damage", "name": "Physical Damage",
              "tag": "affliction_physical_damage", "stats": ["+20 to maximum Life"],
              "enchant": ["Added Small Passive Skills grant: +20 to maximum Life"]}
         ]}
    ]);
    let affixes = json!([
        {"id": "AfflictionNotableFettle", "affix_type": "prefix", "source": "cluster_jewel",
         "affix_name": "Notable", "lines": ["1 Added Passive Skill is Fettle"], "level": 1,
         "group": "AfflictionNotableFettle", "mod_tags": ["resource", "life"],
         "weight_keys": ["affliction_maximum_life", "default"], "weight_vals": [500, 0],
         "weight_multiplier_keys": ["expansion_jewel_small", "default"],
         "weight_multiplier_vals": [100, 0]},
        {"id": "AfflictionNotableForceMultiplier", "affix_type": "prefix",
         "source": "cluster_jewel", "affix_name": "Notable",
         "lines": ["1 Added Passive Skill is Force Multiplier"], "level": 50,
         "group": "AfflictionNotableForceMultiplier", "mod_tags": ["physical"],
         "weight_keys": ["affliction_physical_damage", "default"], "weight_vals": [250, 0],
         "weight_multiplier_keys": ["expansion_jewel_large", "default"],
         "weight_multiplier_vals": [100, 0]},
        {"id": "AfflictionNotableGrimOath", "affix_type": "suffix",
         "source": "cluster_jewel", "affix_name": "of Significance",
         "lines": ["1 Added Passive Skill is Grim Oath"], "level": 68,
         "group": "AfflictionNotableGrimOath", "mod_tags": ["physical", "chaos"],
         "weight_keys": ["affliction_physical_damage", "default"], "weight_vals": [100, 0],
         "weight_multiplier_keys": ["expansion_jewel_large", "default"],
         "weight_multiplier_vals": [100, 0]},
        {"id": "AfflictionJewelSmallPassivesEffect2", "affix_type": "prefix",
         "source": "cluster_jewel", "affix_name": "Potent",
         "lines": ["Added Small Passive Skills have 25% increased effect"], "level": 68,
         "group": "AfflictionJewelSmallPassivesEffect", "mod_tags": [],
         "weight_keys": ["expansion_jewel_large", "expansion_jewel_medium", "default"],
         "weight_vals": [300, 300, 0]},
        {"id": "AfflictionJewelSmallPassivesGrantLife3", "affix_type": "suffix",
         "source": "cluster_jewel", "affix_name": "of Vigour",
         "lines": ["Added Small Passive Skills also grant: +8 to Maximum Life"], "level": 84,
         "group": "AfflictionJewelSmallPassivesGrantLife", "mod_tags": ["resource", "life"],
         "weight_keys": ["expansion_jewel_large", "expansion_jewel_medium", "default"],
         "weight_vals": [300, 300, 0]}
    ]);
    (clusters, affixes)
}

fn cluster_bundle_with_nodes(
    extra_group_nodes: &[u32],
    extra_nodes: Vec<Value>,
) -> Result<crate::GameBundle, Box<dyn std::error::Error>> {
    let mut bundle = cluster_bundle()?;
    let (clusters, affixes) = cluster_game_data();
    let mut raw_data = serde_json::to_value(&bundle.data)?;
    raw_data["cluster_jewels"] = clusters;
    raw_data["item_affixes"] = affixes;
    bundle.data = serde_json::from_value(raw_data)?;

    let mut raw_tree = serde_json::to_value(&bundle.tree)?;
    let group_nodes = raw_tree["groups"][0]["nodes"]
        .as_array_mut()
        .ok_or("group nodes")?;
    for &id in extra_group_nodes {
        group_nodes.push(json!(id));
    }
    raw_tree["nodes"]
        .as_array_mut()
        .ok_or("nodes array")?
        .extend(extra_nodes);
    bundle.tree = serde_json::from_value(raw_tree)?;
    bundle
        .trees
        .insert(bundle.tree.tree_version.clone(), bundle.tree.clone());
    Ok(bundle)
}

fn state_with_cluster_tree() -> Result<AppState, Box<dyn std::error::Error>> {
    // Add the two cluster notables to the passive tree so allocating them applies their stats.
    let bundle = cluster_bundle_with_nodes(
        &[],
        vec![
            json!({
                "mastery_effect_ids": [], "unlock_nodes": [], "free_allocate": false,
                "id": 9001, "name": "Force Multiplier", "kind": "notable",
                "stats": ["+100 to maximum Life"], "out_edges": [], "in_edges": [],
                "grant_passive_points": 0
            }),
            json!({
                "mastery_effect_ids": [], "unlock_nodes": [], "free_allocate": false,
                "id": 9002, "name": "Grim Oath", "kind": "notable",
                "stats": ["+50 to maximum Life"], "out_edges": [], "in_edges": [],
                "grant_passive_points": 0
            }),
        ],
    )?;
    let mut state = AppState::new();
    state.load_bundle(bundle);
    // Start with socket 2491 allocated and empty.
    let empty_socket_xml = CLUSTER_XML.replace("<Socket nodeId=\"2491\" itemId=\"1\"/>", "");
    state.import_build(&empty_socket_xml)?;
    Ok(state)
}

fn large_cluster_spec(equip_socket_node_id: Option<u32>) -> ClusterJewelCraftSpec {
    ClusterJewelCraftSpec {
        base_name: "Large Cluster Jewel".to_owned(),
        passive_count: 8,
        skill_id: "affliction_physical_damage".to_owned(),
        notables: Vec::new(),
        extra_affix_ids: Vec::new(),
        sockets: 2,
        item_level: 84,
        name: None,
        equip_socket_node_id,
    }
}

#[test]
fn cluster_catalog_and_affix_pool_filter_by_size_and_skill() -> TestResult {
    let state = state_with_cluster_tree()?;
    let catalog = state.cluster_jewel_catalog()?;
    assert_eq!(catalog.jewels.len(), 3);
    // Legacy unavailable small skill (`affliction_strength`) is hidden from the catalog.
    let small = &catalog.jewels[0];
    assert_eq!(small.base_name, "Small Cluster Jewel");
    assert_eq!(small.skills.len(), 1);
    assert_eq!(small.skills[0].id, "affliction_maximum_life");

    let large_pool =
        state.cluster_jewel_affixes("Large Cluster Jewel", "affliction_physical_damage")?;
    let notable_names: Vec<&str> = large_pool
        .notables
        .iter()
        .map(|n| n.name.as_str())
        .collect();
    assert_eq!(notable_names, vec!["Force Multiplier", "Grim Oath"]);
    assert_eq!(large_pool.notables[0].affix_type, AffixType::Prefix);
    assert_eq!(large_pool.notables[1].affix_type, AffixType::Suffix);
    assert_eq!(large_pool.prefixes.len(), 1);
    assert_eq!(large_pool.suffixes.len(), 1);

    let small_pool =
        state.cluster_jewel_affixes("Small Cluster Jewel", "affliction_maximum_life")?;
    assert_eq!(small_pool.notables.len(), 1);
    assert_eq!(small_pool.notables[0].name, "Fettle");
    assert_eq!(small_pool.prefixes.len(), 0);
    Ok(())
}

#[test]
fn craft_cluster_jewel_sockets_expands_subgraph_grants_stats_and_undoes() -> TestResult {
    let mut state = state_with_cluster_tree()?;
    let baseline = state
        .evaluate_active_build()?
        .and_then(|out| out.stat("Life"))
        .ok_or("missing baseline Life")?;

    let item_id = state.craft_cluster_jewel(&ClusterJewelCraftSpec {
        base_name: "Large Cluster Jewel".to_owned(),
        passive_count: 8,
        skill_id: "affliction_physical_damage".to_owned(),
        notables: vec![
            "Force Multiplier".to_owned(),
            "AfflictionNotableGrimOath".to_owned(),
        ],
        extra_affix_ids: vec![
            "AfflictionJewelSmallPassivesEffect2".to_owned(),
            "AfflictionJewelSmallPassivesGrantLife3".to_owned(),
        ],
        sockets: 2,
        item_level: 84,
        name: Some("Bramble Glimmer".to_owned()),
        equip_socket_node_id: Some(2491),
    })?;

    // Verify canonical item text parses cleanly with item_craft_state_with_data.
    let doc = state.active_build().ok_or("missing build")?;
    let raw = doc
        .items
        .iter()
        .find(|item| item.id == item_id)
        .ok_or("crafted cluster missing from pool")?;
    let bundle = state.bundle(Game::Poe1).ok_or("missing bundle")?;
    let craft = item_craft_state_with_data(Game::Poe1, raw, Some(&bundle.data));
    assert_eq!(craft.rarity, "RARE");
    assert_eq!(craft.name, "Bramble Glimmer");
    assert_eq!(craft.base_name, "Large Cluster Jewel");

    // Verify pob-poe1 expands the exact expected 8-node subgraph (2 sockets, 2 notables, 4 smalls).
    let (subgraphs, entrance) = mounted_entrance(&state)?;
    let socket_nodes = subgraphs
        .nodes
        .iter()
        .filter(|n| n.kind == NodeKind::JewelSocket)
        .count();
    let notable_nodes: Vec<_> = subgraphs
        .nodes
        .iter()
        .filter(|n| n.kind == NodeKind::Notable)
        .collect();
    let small_nodes = subgraphs
        .nodes
        .iter()
        .filter(|n| n.kind == NodeKind::Normal)
        .count();
    assert_eq!(subgraphs.nodes.len(), 8);
    assert_eq!(socket_nodes, 2);
    assert_eq!(notable_nodes.len(), 2);
    assert_eq!(small_nodes, 4);

    // Allocate the entrance (small passive) and the notable directly adjacent to it (Grim Oath).
    let target_notable = notable_nodes
        .iter()
        .find(|n| n.name == "Grim Oath")
        .ok_or("Grim Oath notable missing from subgraph")?
        .id;
    assert!(state.toggle_passive_node(entrance, 0)?);
    assert!(state.toggle_passive_node(target_notable, 0)?);

    let after = evaluate_build(
        state.active_build().ok_or("missing build")?,
        state.bundle(Game::Poe1).ok_or("missing bundle")?,
    )?
    .stat("Life")
    .ok_or("missing Life after cluster allocation")?;
    // Entrance small passive grants floor((20 + 8) * 1.25) = +35 Life; Grim Oath grants +50.
    assert_eq!(after - baseline, 85.0);

    // Undo allocation x2, then single undo reverts crafting + socketing together.
    state.undo()?;
    state.undo()?;
    state.undo()?;
    assert!(
        state
            .active_build()
            .ok_or("missing build")?
            .items
            .iter()
            .all(|item| item.id != item_id)
    );
    Ok(())
}

#[test]
fn craft_cluster_jewel_validates_bounds_sockets_and_affix_budget() -> TestResult {
    let mut state = state_with_cluster_tree()?;
    let base_spec = large_cluster_spec(None);

    // Out-of-range passive count.
    let mut bad_nodes = base_spec.clone();
    bad_nodes.passive_count = 7;
    assert!(matches!(
        state.craft_cluster_jewel(&bad_nodes),
        Err(AppError::InvalidInput(_))
    ));

    // Too many sockets for Small Cluster Jewel.
    let bad_sockets = ClusterJewelCraftSpec {
        base_name: "Small Cluster Jewel".to_owned(),
        passive_count: 2,
        skill_id: "affliction_maximum_life".to_owned(),
        sockets: 1,
        ..base_spec.clone()
    };
    assert!(matches!(
        state.craft_cluster_jewel(&bad_sockets),
        Err(AppError::InvalidInput(_))
    ));

    // Unrollable notable on Large Physical cluster.
    let mut bad_notable = base_spec.clone();
    bad_notable.notables = vec!["Fettle".to_owned()];
    assert!(matches!(
        state.craft_cluster_jewel(&bad_notable),
        Err(AppError::InvalidInput(_))
    ));

    // Notable affix ID passed via extra_affix_ids is rejected to prevent bypassing max_notables.
    let mut notable_in_extra = base_spec.clone();
    notable_in_extra.extra_affix_ids = vec!["AfflictionNotableGrimOath".to_owned()];
    assert!(matches!(
        state.craft_cluster_jewel(&notable_in_extra),
        Err(AppError::InvalidInput(_))
    ));

    // Affix required level exceeding item_level is rejected for both notables and extra affixes.
    let mut low_ilvl_notable = base_spec.clone();
    low_ilvl_notable.item_level = 60;
    low_ilvl_notable.notables = vec!["Grim Oath".to_owned()];
    assert!(matches!(
        state.craft_cluster_jewel(&low_ilvl_notable),
        Err(AppError::InvalidInput(_))
    ));

    let mut low_ilvl_extra = base_spec;
    low_ilvl_extra.item_level = 75;
    low_ilvl_extra.extra_affix_ids = vec!["AfflictionJewelSmallPassivesGrantLife3".to_owned()];
    assert!(matches!(
        state.craft_cluster_jewel(&low_ilvl_extra),
        Err(AppError::InvalidInput(_))
    ));
    Ok(())
}

#[test]
fn cluster_craft_requires_fields() -> TestResult {
    let spec = serde_json::to_value(large_cluster_spec(None))?;
    for field in ["notables", "extra_affix_ids", "sockets", "item_level"] {
        let mut missing = spec.clone();
        missing
            .as_object_mut()
            .ok_or("not an object")?
            .remove(field);
        assert!(
            serde_json::from_value::<ClusterJewelCraftSpec>(missing).is_err(),
            "{field}"
        );
    }
    Ok(())
}

#[test]
fn craft_cluster_jewel_uses_required_sockets() -> TestResult {
    let mut state = state_with_cluster_tree()?;
    let small_spec: ClusterJewelCraftSpec = serde_json::from_value(json!({
        "base_name": "Small Cluster Jewel",
        "passive_count": 3,
        "skill_id": "affliction_maximum_life",
        "notables": [], "extra_affix_ids": [], "sockets": 0, "item_level": 84
    }))?;
    let medium_spec: ClusterJewelCraftSpec = serde_json::from_value(json!({
        "base_name": "Medium Cluster Jewel",
        "passive_count": 5,
        "skill_id": "affliction_area_damage",
        "notables": [], "extra_affix_ids": [], "sockets": 1, "item_level": 84
    }))?;
    let large_spec: ClusterJewelCraftSpec = serde_json::from_value(json!({
        "base_name": "Large Cluster Jewel",
        "passive_count": 8,
        "skill_id": "affliction_physical_damage",
        "notables": [], "extra_affix_ids": [], "sockets": 2, "item_level": 84
    }))?;

    let small_id = state.craft_cluster_jewel(&small_spec)?;
    let medium_id = state.craft_cluster_jewel(&medium_spec)?;
    let large_id = state.craft_cluster_jewel(&large_spec)?;

    let doc = state.active_build().ok_or("missing build")?;
    let text_of = |id: u32| -> Result<&str, &'static str> {
        doc.items
            .iter()
            .find(|item| item.id == id)
            .map(|item| item.text.as_str())
            .ok_or("missing crafted cluster")
    };
    assert!(!text_of(small_id)?.contains("Jewel Socket"));
    assert!(text_of(medium_id)?.contains("{enchant}1 Added Passive Skill is a Jewel Socket"));
    assert!(text_of(large_id)?.contains("{enchant}2 Added Passive Skills are Jewel Sockets"));
    Ok(())
}

fn state_with_destination_sockets() -> Result<AppState, Box<dyn std::error::Error>> {
    let bundle = cluster_bundle_with_nodes(
        &[37898],
        vec![
            json!({
                "mastery_effect_ids": [], "unlock_nodes": [], "free_allocate": false,
                "id": 5, "name": "Basic Jewel Socket", "kind": "jewel_socket",
                "group_id": 7, "orbit": 1, "orbit_index": 1,
                "out_edges": [], "in_edges": [], "stats": [], "grant_passive_points": 0
            }),
            json!({
                "mastery_effect_ids": [], "unlock_nodes": [], "free_allocate": false,
                "id": 37898, "name": "Medium Position Proxy", "kind": "normal",
                "group_id": 7, "orbit": null, "orbit_index": null,
                "out_edges": [], "in_edges": [], "stats": [], "grant_passive_points": 0
            }),
        ],
    )?;
    let xml = "\
<PathOfBuilding><Build level=\"40\" className=\"Marauder\"/>\
<Tree activeSpec=\"1\"><Spec treeVersion=\"3_30\" classId=\"1\" nodes=\"1,2,5,2491,10532\">\
<Sockets><Socket nodeId=\"5\" itemId=\"1\"/><Socket nodeId=\"10532\" itemId=\"2\"/></Sockets>\
</Spec></Tree>\
<Items activeItemSet=\"1\">\
<Item id=\"1\">Rarity: RARE\nBase Eye\nCobalt Jewel\n+10 to maximum Life</Item>\
<Item id=\"2\">Rarity: RARE\nInner Eye\nCrimson Jewel\n+10 to Strength</Item>\
<ItemSet id=\"1\"/></Items></PathOfBuilding>";
    let mut state = AppState::new();
    state.load_bundle(bundle);
    state.import_build(xml)?;
    Ok(state)
}

#[test]
fn craft_cluster_jewel_validates_destination_socket_compatibility() -> TestResult {
    let mut state = state_with_destination_sockets()?;

    let err = state.craft_cluster_jewel(&large_cluster_spec(Some(5)));
    assert!(matches!(err, Err(AppError::InvalidInput(ref msg)) if msg.contains("expansion")));
    let doc = state.active_build().ok_or("missing build")?;
    assert_eq!(doc.items.len(), 2);
    assert_eq!(active_spec(doc).and_then(|s| s.sockets.get(&5)), Some(&1));
    assert!(!state.can_undo(), "rejected craft must not push undo");

    // Unmounted child Medium socket is rejected before parent Large cluster mounts it.
    let medium = ClusterJewelCraftSpec {
        base_name: "Medium Cluster Jewel".to_owned(),
        passive_count: 5,
        skill_id: "affliction_area_damage".to_owned(),
        sockets: 1,
        equip_socket_node_id: Some(10532),
        ..large_cluster_spec(None)
    };
    assert!(matches!(
        state.craft_cluster_jewel(&medium),
        Err(AppError::InvalidInput(ref msg)) if msg.contains("not mounted")
    ));
    assert!(!state.can_undo());

    // Valid outer Large socket mounts the Large cluster subgraph (including child socket 10532).
    let large_id = state.craft_cluster_jewel(&large_cluster_spec(Some(2491)))?;
    let doc = state.active_build().ok_or("missing build")?;
    assert_eq!(
        active_spec(doc).and_then(|s| s.sockets.get(&2491)),
        Some(&large_id)
    );
    assert_eq!(
        cluster_subgraphs(doc, state.active_tree()?.ok_or("missing tree")?)
            .nodes
            .len(),
        8
    );

    // Large cluster does not fit in mounted child Medium socket 10532; existing jewel & undo stay.
    let err = state.craft_cluster_jewel(&large_cluster_spec(Some(10532)));
    assert!(matches!(
        err,
        Err(AppError::InvalidInput(ref msg)) if msg.contains("Medium expansion socket 10532")
    ));
    let doc = state.active_build().ok_or("missing build")?;
    assert_eq!(doc.items.len(), 3);
    assert_eq!(
        active_spec(doc).and_then(|s| s.sockets.get(&10532)),
        Some(&2)
    );
    state.undo()?;
    assert!(!state.can_undo());
    state.redo()?;

    // Medium cluster fits in mounted child Medium socket 10532 and mounts its nested subgraph.
    let medium_id = state.craft_cluster_jewel(&medium)?;
    let doc = state.active_build().ok_or("missing build")?;
    assert_eq!(
        active_spec(doc).and_then(|s| s.sockets.get(&10532)),
        Some(&medium_id)
    );
    assert_eq!(
        cluster_subgraphs(doc, state.active_tree()?.ok_or("missing tree")?)
            .nodes
            .len(),
        13
    );
    Ok(())
}
