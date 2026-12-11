use std::collections::BTreeMap;

use pob_core::Game;
use pob_core::build_xml::TreeSpec;
use pob_core::tree_url::{TreeUrlError, decode_tree_url, encode_tree_url};
use pob_data_gen::tree::TreeAlternateAscendancy;
use pob_poe1::calc::cluster_subgraphs;
use serde_json::json;

use super::cluster_tests::{CLUSTER_XML, cluster_bundle, mounted_entrance};
use super::tests::{TestResult, asc_node, test_bundle_with_masteries, test_class, test_node};
use crate::evaluate::active_spec;
use crate::{AppError, AppState, GameBundle};

/// Two classes: Marauder (start 1 -> 2 -> 3[mastery], ascendancies Juggernaut 10->11 and
/// Berserker 12->13) and Witch (start 20 -> 21, ascendancy Necromancer 30), and bloodline 5
/// (Oshabi 40 -> 41).
fn migration_bundle() -> Result<GameBundle, Box<dyn std::error::Error>> {
    let mut mastery = test_node(3, "Life Mastery", "mastery", &[], &[]);
    mastery["mastery_effect_ids"] = json!([500]);
    let mut bundle = test_bundle_with_masteries(
        Game::Poe1,
        "test",
        &[
            test_class(1, "Marauder", 1, &["Juggernaut", "Berserker"]),
            test_class(3, "Witch", 20, &["Necromancer"]),
        ],
        &json!([]),
        &[
            test_node(1, "Marauder Start", "class_start", &[2], &[]),
            test_node(2, "Marauder Path", "normal", &[3], &["+10 to Strength"]),
            mastery,
            asc_node(10, "Juggernaut", "ascendancy_start", "Juggernaut", &[11]),
            asc_node(11, "Unbreakable", "notable", "Juggernaut", &[]),
            asc_node(12, "Berserker", "ascendancy_start", "Berserker", &[13]),
            asc_node(13, "Aspect of Carnage", "notable", "Berserker", &[]),
            test_node(20, "Witch Start", "class_start", &[21], &[]),
            test_node(21, "Witch Path", "normal", &[], &["+10 to Intelligence"]),
            asc_node(30, "Necromancer", "ascendancy_start", "Necromancer", &[]),
            asc_node(40, "Oshabi Bloodline", "ascendancy_start", "Oshabi", &[41]),
            asc_node(41, "Oshabi Notable", "notable", "Oshabi", &[]),
        ],
        &json!({"500": ["+50 to maximum Life"]}),
    )?;
    let bloodline = TreeAlternateAscendancy {
        id: 5,
        upstream_id: "Oshabi".to_owned(),
        name: "Oshabi Bloodline".to_owned(),
        start_node: Some(40),
    };
    bundle.tree.alternate_ascendancies = vec![bloodline.clone()];
    for tree in bundle.trees.values_mut() {
        tree.alternate_ascendancies = vec![bloodline.clone()];
    }
    Ok(bundle)
}

const MARAUDER_JUGG_XML: &str = "\
<PathOfBuilding><Build level=\"50\" className=\"Marauder\" ascendClassName=\"Juggernaut\"/>\
<Tree activeSpec=\"1\"><Spec classId=\"1\" ascendClassId=\"1\" \
nodes=\"1,2,3,10,11\" masteryEffects=\"{3,500}\"/></Tree></PathOfBuilding>";

#[test]
fn class_switch_swaps_start_nodes_prunes_orphans_and_undoes() -> TestResult {
    let mut state = AppState::new();
    state.load_bundle(migration_bundle()?);
    state.import_build(MARAUDER_JUGG_XML)?;
    let original_spec = active_spec(state.active_build().ok_or("missing")?)
        .ok_or("spec")?
        .clone();

    state.set_build_header(50, "Witch", Some("Necromancer".to_owned()), None)?;
    let switched = active_spec(state.active_build().ok_or("missing")?).ok_or("spec")?;
    assert_eq!(switched.nodes, vec![20, 30]);
    assert_eq!(switched.mastery_effects, Vec::<(u32, u32)>::new());

    state.undo()?;
    let restored = active_spec(state.active_build().ok_or("missing")?).ok_or("spec")?;
    assert_eq!(restored, &original_spec);
    Ok(())
}

#[test]
fn ascendancy_switch_keeps_main_tree_and_swaps_ascendancy_nodes() -> TestResult {
    let mut state = AppState::new();
    state.load_bundle(migration_bundle()?);
    state.import_build(MARAUDER_JUGG_XML)?;

    state.set_build_header(50, "Marauder", Some("Berserker".to_owned()), None)?;
    let switched = active_spec(state.active_build().ok_or("missing")?).ok_or("spec")?;
    assert_eq!(switched.nodes, vec![1, 2, 3, 12]);
    assert_eq!(switched.mastery_effects, vec![(3, 500)]);

    state.set_build_header(50, "Marauder", None, None)?;
    let cleared = active_spec(state.active_build().ok_or("missing")?).ok_or("spec")?;
    assert_eq!(cleared.nodes, vec![1, 2, 3]);
    Ok(())
}

#[test]
fn class_and_ascendancy_switch_preserve_already_disconnected_nodes() -> TestResult {
    let mut state = AppState::new();
    state.load_bundle(migration_bundle()?);
    // Node 21 is allocated in isolation (for example via Thread of Hope / Impossible Escape).
    state.import_build(
        "<PathOfBuilding><Build level=\"50\" className=\"Marauder\" \
         ascendClassName=\"Juggernaut\"/>\
         <Tree activeSpec=\"1\"><Spec classId=\"1\" ascendClassId=\"1\" \
         nodes=\"1,2,3,10,11,21\" masteryEffects=\"{3,500}\"/></Tree></PathOfBuilding>",
    )?;

    // Ascendancy-only switch preserves disconnected node 21 and the main tree.
    state.set_build_header(50, "Marauder", Some("Berserker".to_owned()), None)?;
    let asc_switched = active_spec(state.active_build().ok_or("missing")?).ok_or("spec")?;
    assert_eq!(asc_switched.nodes, vec![1, 2, 3, 21, 12]);
    assert_eq!(asc_switched.mastery_effects, vec![(3, 500)]);

    // Class switch prunes old connected nodes (2, 3) and keeps 21 (which also links to Witch 20).
    state.set_build_header(50, "Witch", Some("Necromancer".to_owned()), None)?;
    let class_switched = active_spec(state.active_build().ok_or("missing")?).ok_or("spec")?;
    assert!(class_switched.nodes.contains(&20));
    assert!(class_switched.nodes.contains(&21));
    assert!(class_switched.nodes.contains(&30));
    assert!(!class_switched.nodes.contains(&2));
    assert!(!class_switched.nodes.contains(&3));
    Ok(())
}

#[test]
fn poe2_class_switch_handles_shared_start_weapon_sets_and_internal_ids() -> TestResult {
    let bundle = test_bundle_with_masteries(
        Game::Poe2,
        "test",
        &[
            test_class(1, "Sorceress", 1, &["Stormweaver"]),
            test_class(2, "Witch", 1, &["Infernalist"]),
            test_class(3, "Warrior", 20, &["Titan"]),
        ],
        &json!([]),
        &[
            test_node(1, "Int Start", "class_start", &[2], &[]),
            test_node(2, "Int Hub", "normal", &[3], &["+5 to Intelligence"]),
            test_node(3, "Set 1 Branch", "normal", &[], &["+5 to Intelligence"]),
            asc_node(10, "Stormweaver", "ascendancy_start", "Stormweaver", &[11]),
            asc_node(11, "Storm", "notable", "Stormweaver", &[]),
            asc_node(12, "Infernalist", "ascendancy_start", "Infernalist", &[]),
            test_node(20, "Str Start", "class_start", &[], &[]),
            asc_node(30, "Titan", "ascendancy_start", "Titan", &[]),
        ],
        &json!({}),
    )?;
    let mut state = AppState::new();
    state.load_bundle(bundle);
    state.import_build(
        "<PathOfBuilding2><Build level=\"30\" className=\"Sorceress\" \
         ascendClassName=\"Stormweaver\"/>\
         <Tree activeSpec=\"1\"><Spec classId=\"1\" ascendClassId=\"1\" \
         classInternalId=\"1\" ascendancyInternalId=\"99\" nodes=\"1,2,3,10,11\">\
         <WeaponSet1 nodes=\"3\"/></Spec></Tree></PathOfBuilding2>",
    )?;

    // Switching to Witch shares start node 1, keeping main and weapon-set nodes connected to it.
    state.set_build_header(30, "Witch", Some("Infernalist".to_owned()), None)?;
    let shared = active_spec(state.active_build().ok_or("missing")?).ok_or("spec")?;
    assert_eq!(shared.class_id, Some(2));
    assert_eq!(shared.class_internal_id, Some(2));
    assert_eq!(shared.ascendancy_internal_id, None);
    assert_eq!(shared.nodes, vec![1, 2, 3, 12]);
    assert_eq!(shared.weapon_sets.get(&1), Some(&vec![3]));

    // Switching to Warrior changes the start node, pruning both main and weapon-set branches.
    state.set_build_header(30, "Warrior", Some("Titan".to_owned()), None)?;
    let moved = active_spec(state.active_build().ok_or("missing")?).ok_or("spec")?;
    assert_eq!(moved.nodes, vec![20, 30]);
    assert!(moved.weapon_sets.is_empty());
    Ok(())
}

#[test]
fn class_switch_prunes_mounted_cluster_nodes_while_ascendancy_switch_keeps_them() -> TestResult {
    let mut start = test_node(1, "Marauder Start", "class_start", &[2], &[]);
    start["group_id"] = json!(7);
    start["orbit"] = json!(0);
    start["orbit_index"] = json!(0);
    let mut bridge = test_node(2, "Bridge", "normal", &[2491], &["+10 to Strength"]);
    bridge["group_id"] = json!(7);
    bridge["orbit"] = json!(1);
    bridge["orbit_index"] = json!(0);
    let mut socket = test_node(2491, "Large Socket", "jewel_socket", &[], &[]);
    socket["group_id"] = json!(7);
    socket["orbit"] = json!(1);
    socket["orbit_index"] = json!(0);
    let mut proxy = test_node(28650, "Proxy", "normal", &[], &[]);
    proxy["group_id"] = json!(7);
    let bundle = test_bundle_with_masteries(
        Game::Poe1,
        "3_30",
        &[
            test_class(1, "Marauder", 1, &["Juggernaut", "Berserker"]),
            test_class(3, "Witch", 20, &["Necromancer"]),
        ],
        &json!([{"id": 7, "x": 100.0, "y": 200.0, "orbits": [0, 1, 2], "nodes": [28650]}]),
        &[
            start,
            bridge,
            socket,
            proxy,
            asc_node(10, "Juggernaut", "ascendancy_start", "Juggernaut", &[11]),
            asc_node(11, "Unbreakable", "notable", "Juggernaut", &[]),
            asc_node(12, "Berserker", "ascendancy_start", "Berserker", &[]),
            test_node(20, "Witch Start", "class_start", &[], &[]),
            asc_node(30, "Necromancer", "ascendancy_start", "Necromancer", &[]),
        ],
        &json!({}),
    )?;
    let mut state = AppState::new();
    state.load_bundle(bundle);
    state.import_build(
        "<PathOfBuilding><Build level=\"40\" className=\"Marauder\" \
         ascendClassName=\"Juggernaut\"/>\
         <Tree activeSpec=\"1\"><Spec treeVersion=\"3_30\" classId=\"1\" ascendClassId=\"1\" \
         nodes=\"1,2,2491,10,11\"><Sockets><Socket nodeId=\"2491\" itemId=\"1\"/></Sockets>\
         </Spec></Tree><Items activeItemSet=\"1\"><Item id=\"1\">Rarity: RARE\n\
         Pandemonium Shine\nLarge Cluster Jewel\nImplicits: 0\nAdds 8 Passive Skills\n\
         2 Added Passive Skills are Jewel Sockets\n\
         Added Small Passive Skills grant: +10 to Maximum Life\n</Item>\
         <ItemSet id=\"1\"/></Items></PathOfBuilding>",
    )?;

    let entrance = *cluster_subgraphs(
        state.active_build().ok_or("missing")?,
        state.active_tree()?.ok_or("missing")?,
    )
    .links
    .get(&2491)
    .and_then(|neighbors| neighbors.iter().find(|&&id| id >= 65_536))
    .ok_or("missing cluster entrance")?;
    state.toggle_passive_node(entrance, 0)?;

    // Ascendancy switch preserves the mounted cluster node.
    state.set_build_header(40, "Marauder", Some("Berserker".to_owned()), None)?;
    let after_asc = active_spec(state.active_build().ok_or("missing")?).ok_or("spec")?;
    assert!(after_asc.nodes.contains(&entrance));

    // Class switch prunes both the outer socket and the mounted cluster node.
    state.set_build_header(40, "Witch", Some("Necromancer".to_owned()), None)?;
    let after_class = active_spec(state.active_build().ok_or("missing")?).ok_or("spec")?;
    assert_eq!(after_class.nodes, vec![20, 30]);
    Ok(())
}

fn sorted_spec_nodes(state: &AppState) -> Result<Vec<u32>, Box<dyn std::error::Error>> {
    let spec = active_spec(state.active_build().ok_or("missing build")?).ok_or("spec")?;
    let mut nodes = spec.nodes.clone();
    nodes.sort_unstable();
    Ok(nodes)
}

/// Imports a Marauder (class 1) tree URL with `nodes` and `mastery_effects` and returns the spec.
fn import_marauder_url(
    state: &mut AppState,
    nodes: Vec<u32>,
    mastery_effects: Vec<(u32, u32)>,
) -> Result<TreeSpec, Box<dyn std::error::Error>> {
    let spec = TreeSpec {
        class_id: Some(1),
        nodes,
        mastery_effects,
        ..TreeSpec::default()
    };
    state.import_tree_url(&encode_tree_url(Game::Poe1, &spec, None)?)?;
    Ok(active_spec(state.active_build().ok_or("missing build")?)
        .ok_or("spec")?
        .clone())
}

#[test]
fn tree_url_round_trip_keeps_bloodline_start_and_nodes() -> TestResult {
    let mut state = AppState::new();
    state.load_bundle(migration_bundle()?);
    state.import_build(
        "<PathOfBuilding><Build level=\"50\" className=\"Marauder\" \
         ascendClassName=\"Juggernaut\"/><Tree activeSpec=\"1\"><Spec classId=\"1\" \
         ascendClassId=\"1\" secondaryAscendClassId=\"5\" nodes=\"1,2,3,10,11,40,41\" \
         masteryEffects=\"{3,500}\"/></Tree></PathOfBuilding>",
    )?;
    let original = sorted_spec_nodes(&state)?;

    let url = state.export_active_tree_url()?;
    let decoded = decode_tree_url(Game::Poe1, &url)?;
    // Like upstream `EncodeURL`, the URL has no start nodes (1, 10, and bloodline start 40).
    assert_eq!(decoded.nodes, vec![2, 3, 11, 41]);
    assert_eq!(decoded.secondary_ascend_class_id, 5);

    // Import into a Witch build: like `SelectSecondaryAscendClass`, the bloodline start returns.
    state.set_build_header(50, "Witch", None, None)?;
    state.import_tree_url(&url)?;
    assert_eq!(sorted_spec_nodes(&state)?, original);
    let doc = state.active_build().ok_or("missing build")?;
    assert_eq!(doc.meta.class_name.as_deref(), Some("Marauder"));
    let spec = active_spec(doc).ok_or("spec")?;
    assert_eq!(spec.secondary_ascend_class_id, 5);
    assert_eq!(spec.mastery_effects, vec![(3, 500)]);
    assert_eq!(state.export_active_tree_url()?, url);
    Ok(())
}

#[test]
fn tree_url_import_drops_unknown_nodes_and_invalid_mastery_effects() -> TestResult {
    let mut state = AppState::new();
    state.load_bundle(migration_bundle()?);
    state.import_build(MARAUDER_JUGG_XML)?;
    let spec = import_marauder_url(&mut state, vec![2, 3, 999, 65_540], vec![(3, 777)])?;
    // Node 999 is not in the tree, and no cluster jewel generates node 65540.
    assert_eq!(spec.nodes, vec![1, 2, 3]);
    assert_eq!(spec.mastery_effects, Vec::<(u32, u32)>::new());
    Ok(())
}

/// Returns a cluster build with the entrance node of the jewel on socket 2491 allocated.
fn allocated_cluster_state() -> Result<(AppState, u32), Box<dyn std::error::Error>> {
    let mut state = AppState::new();
    state.load_bundle(cluster_bundle()?);
    state.import_build(CLUSTER_XML)?;
    let (_, entrance) = mounted_entrance(&state)?;
    state.toggle_passive_node(entrance, 0)?;
    Ok((state, entrance))
}

#[test]
fn tree_url_import_mounts_cluster_nodes_on_newly_allocated_sockets() -> TestResult {
    let (mut state, entrance) = allocated_cluster_state()?;
    let url = state.export_active_tree_url()?;

    // Unallocating socket 2491 unmounts its jewel before the import allocates it again.
    assert!(!state.toggle_passive_node(2491, 0)?);
    assert_eq!(sorted_spec_nodes(&state)?, vec![1, 2]);
    state.import_tree_url(&url)?;
    assert_eq!(sorted_spec_nodes(&state)?, vec![1, 2, 2491, entrance]);
    assert_eq!(state.export_active_tree_url()?, url);

    assert!(!state.toggle_passive_node(2491, 0)?);
    let phantom = 65_536 + 0xFFFF;
    let spec = import_marauder_url(&mut state, vec![2, 2491, entrance, phantom], Vec::new())?;
    assert_eq!(spec.nodes, vec![1, 2, 2491, entrance]);
    Ok(())
}

#[test]
fn tree_url_import_drops_cluster_nodes_of_unallocated_sockets() -> TestResult {
    let (mut state, entrance) = allocated_cluster_state()?;
    let spec = import_marauder_url(&mut state, vec![2, entrance], Vec::new())?;
    assert_eq!(spec.nodes, vec![1, 2]);
    Ok(())
}

#[test]
fn poe2_tree_url_import_clears_secondary_ascendancy() -> TestResult {
    let bundle = test_bundle_with_masteries(
        Game::Poe2,
        "test",
        &[test_class(1, "Sorceress", 1, &["Stormweaver"])],
        &json!([]),
        &[
            test_node(1, "Int Start", "class_start", &[2], &[]),
            test_node(2, "Int Hub", "normal", &[], &["+5 to Intelligence"]),
            asc_node(10, "Stormweaver", "ascendancy_start", "Stormweaver", &[]),
        ],
        &json!({}),
    )?;
    let mut state = AppState::new();
    state.load_bundle(bundle);
    state.import_build(
        "<PathOfBuilding2><Build level=\"30\" className=\"Sorceress\"/>\
         <Tree activeSpec=\"1\"><Spec classId=\"1\" nodes=\"1\"/></Tree></PathOfBuilding2>",
    )?;
    let url_spec = TreeSpec {
        class_id: Some(1),
        ascend_class_id: Some(1),
        secondary_ascend_class_id: 5,
        nodes: vec![2],
        ..TreeSpec::default()
    };
    state.import_tree_url(&encode_tree_url(Game::Poe2, &url_spec, None)?)?;

    let spec = active_spec(state.active_build().ok_or("missing build")?).ok_or("spec")?;
    assert_eq!(spec.secondary_ascend_class_id, 0);
    assert_eq!(spec.nodes, vec![1, 10, 2]);
    let exported = decode_tree_url(Game::Poe2, &state.export_active_tree_url()?)?;
    assert_eq!(exported.secondary_ascend_class_id, 0);
    Ok(())
}

#[test]
fn tree_url_import_updates_class_clears_weapon_sets_undoes_and_evaluates() -> TestResult {
    let mut state = AppState::new();
    state.load_bundle(migration_bundle()?);
    let initial = state.import_build(
        "<PathOfBuilding><Build level=\"50\" className=\"Marauder\"/>\
         <Tree activeSpec=\"1\"><Spec classId=\"1\" nodes=\"1,2\">\
         <WeaponSet1 nodes=\"2\"/></Spec></Tree></PathOfBuilding>",
    )?;
    let initial_int = initial.output.and_then(|out| out.stat("Int"));
    let url = encode_tree_url(
        Game::Poe1,
        &TreeSpec {
            class_id: Some(3),
            ascend_class_id: Some(1),
            nodes: vec![21],
            ..TreeSpec::default()
        },
        None,
    )?;

    let output = state.import_tree_url(&url)?;
    assert!(state.is_dirty());
    let doc = state.active_build().ok_or("missing build")?;
    assert_eq!(doc.meta.class_name.as_deref(), Some("Witch"));
    assert_eq!(doc.meta.ascend_class_name.as_deref(), Some("Necromancer"));
    let spec = active_spec(doc).ok_or("spec")?;
    assert_eq!(spec.nodes, vec![20, 30, 21]);
    assert_eq!(spec.weapon_sets, BTreeMap::new());
    assert_eq!(initial_int, Some(15.0));
    assert_eq!(output.stat("Int"), Some(25.0));

    state.undo()?;
    assert!(!state.is_dirty());
    let undone = active_spec(state.active_build().ok_or("missing")?).ok_or("spec")?;
    assert_eq!(undone.nodes, vec![1, 2]);
    assert_eq!(undone.weapon_sets.get(&1), Some(&vec![2]));
    state.redo()?;
    assert_eq!(sorted_spec_nodes(&state)?, vec![20, 21, 30]);
    Ok(())
}

#[test]
fn tree_url_import_rejects_invalid_input_and_missing_game_data() -> TestResult {
    let mut no_data = AppState::new();
    assert!(matches!(
        no_data.import_tree_url("AAAABgEAAAAA"),
        Err(AppError::NoActiveBuild)
    ));
    no_data.import_build(MARAUDER_JUGG_XML)?;
    let before = no_data.active_build().cloned();
    assert!(matches!(
        no_data.import_tree_url("AAAABgMAAAAA"),
        Err(AppError::BundleNotLoaded(Game::Poe1))
    ));
    assert_eq!(no_data.active_build().cloned(), before);
    assert!(!no_data.can_undo());

    let mut state = AppState::new();
    state.load_bundle(migration_bundle()?);
    state.import_build(MARAUDER_JUGG_XML)?;
    let before = state.active_build().cloned();
    assert!(matches!(
        state.import_tree_url("not!valid!url"),
        Err(AppError::TreeUrl(TreeUrlError::InvalidBase64(_)))
    ));
    let invalid_specs = [(99, 0, 0), (3, 2, 0), (1, 0, 9)];
    for (class_id, ascend_class_id, secondary_ascend_class_id) in invalid_specs {
        let spec = TreeSpec {
            class_id: Some(class_id),
            ascend_class_id: Some(ascend_class_id),
            secondary_ascend_class_id,
            ..TreeSpec::default()
        };
        assert!(matches!(
            state.import_tree_url(&encode_tree_url(Game::Poe1, &spec, None)?),
            Err(AppError::InvalidInput(_))
        ));
    }
    assert_eq!(state.active_build().cloned(), before);
    assert!(!state.can_undo());
    Ok(())
}
