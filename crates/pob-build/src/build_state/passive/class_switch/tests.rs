use pob_core::Game;
use pob_data_gen::tree::TreeAlternateAscendancy;
use pob_poe1::calc::cluster_subgraphs;
use serde_json::json;

use super::super::tests::{TestResult, asc_node, test_class, test_data_with_masteries, test_node};
use crate::evaluate::active_spec;
use crate::{BuildState, GameData};

/// Two classes: Marauder (start 1 -> 2 -> 3[mastery], ascendancies Juggernaut 10->11 and
/// Berserker 12->13) and Witch (start 20 -> 21, ascendancy Necromancer 30), and bloodline 5
/// (Oshabi 40 -> 41).
pub(in crate::build_state::passive) fn migration_data()
-> Result<GameData, Box<dyn std::error::Error>> {
    let mut mastery = test_node(3, "Life Mastery", "mastery", &[], &[]);
    mastery["mastery_effect_ids"] = json!([500]);
    let mut game_data = test_data_with_masteries(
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
            asc_node(41, "Oshabi Notable", "notable", "Oshabi", &[40]),
        ],
        &json!({"500": ["+50 to maximum Life"]}),
    )?;
    let bloodline = TreeAlternateAscendancy {
        id: 5,
        upstream_id: "Oshabi".to_owned(),
        name: "Oshabi Bloodline".to_owned(),
        start_node: Some(40),
    };
    game_data.tree.alternate_ascendancies = vec![bloodline.clone()];
    for tree in game_data.trees.loaded_mut() {
        tree.alternate_ascendancies = vec![bloodline.clone()];
    }
    Ok(game_data)
}

pub(in crate::build_state::passive) const MARAUDER_JUGG_XML: &str = "\
<PathOfBuilding><Build level=\"50\" className=\"Marauder\" ascendClassName=\"Juggernaut\"/>\
<Tree activeSpec=\"1\"><Spec treeVersion=\"test\" classId=\"1\" ascendClassId=\"1\" \
nodes=\"1,2,3,10,11\" masteryEffects=\"{3,500}\"/></Tree></PathOfBuilding>";

#[test]
fn class_switch_swaps_start_nodes_prunes_orphans_and_undoes() -> TestResult {
    let mut state = BuildState::new();
    state.load_game_data(migration_data()?);
    state.import_build(MARAUDER_JUGG_XML)?;
    let original_spec = active_spec(state.active_build().ok_or("missing")?)
        .ok_or("spec")?
        .clone();

    state.set_build_header(Some(50), "Witch", Some("Necromancer"), None)?;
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
    let mut state = BuildState::new();
    state.load_game_data(migration_data()?);
    state.import_build(MARAUDER_JUGG_XML)?;

    state.set_build_header(Some(50), "Marauder", Some("Berserker"), None)?;
    let switched = active_spec(state.active_build().ok_or("missing")?).ok_or("spec")?;
    assert_eq!(switched.nodes, vec![1, 2, 3, 12]);
    assert_eq!(switched.mastery_effects, vec![(3, 500)]);

    state.set_build_header(Some(50), "Marauder", None, None)?;
    let cleared = active_spec(state.active_build().ok_or("missing")?).ok_or("spec")?;
    assert_eq!(cleared.nodes, vec![1, 2, 3]);
    Ok(())
}

#[test]
fn class_and_ascendancy_switch_preserve_already_disconnected_nodes() -> TestResult {
    let mut state = BuildState::new();
    state.load_game_data(migration_data()?);
    // Node 21 is allocated in isolation (for example via Thread of Hope / Impossible Escape).
    state.import_build(
        "<PathOfBuilding><Build level=\"50\" className=\"Marauder\" \
         ascendClassName=\"Juggernaut\"/>\
         <Tree activeSpec=\"1\"><Spec treeVersion=\"test\" classId=\"1\" ascendClassId=\"1\" \
         nodes=\"1,2,3,10,11,21\" masteryEffects=\"{3,500}\"/></Tree></PathOfBuilding>",
    )?;

    // Ascendancy-only switch preserves disconnected node 21 and the main tree.
    state.set_build_header(Some(50), "Marauder", Some("Berserker"), None)?;
    let asc_switched = active_spec(state.active_build().ok_or("missing")?).ok_or("spec")?;
    assert_eq!(asc_switched.nodes, vec![1, 2, 3, 21, 12]);
    assert_eq!(asc_switched.mastery_effects, vec![(3, 500)]);

    // Class switch prunes old connected nodes (2, 3) and keeps 21 (which also links to Witch 20).
    state.set_build_header(Some(50), "Witch", Some("Necromancer"), None)?;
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
    let game_data = test_data_with_masteries(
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
    let mut state = BuildState::new();
    state.load_game_data(game_data);
    state.import_build(
        "<PathOfBuilding2><Build level=\"30\" className=\"Sorceress\" \
         ascendClassName=\"Stormweaver\"/>\
         <Tree activeSpec=\"1\"><Spec treeVersion=\"test\" classId=\"1\" ascendClassId=\"1\" \
         classInternalId=\"1\" ascendancyInternalId=\"99\" nodes=\"1,2,3,10,11\">\
         <WeaponSet1 nodes=\"3\"/></Spec></Tree></PathOfBuilding2>",
    )?;

    // Switching to Witch shares start node 1, keeping main and weapon-set nodes connected to it.
    state.set_build_header(Some(30), "Witch", Some("Infernalist"), None)?;
    let shared = active_spec(state.active_build().ok_or("missing")?).ok_or("spec")?;
    assert_eq!(shared.class_id, Some(2));
    assert_eq!(shared.class_internal_id, Some(2));
    assert_eq!(shared.ascendancy_internal_id, None);
    assert_eq!(shared.nodes, vec![1, 2, 3, 12]);
    assert_eq!(shared.weapon_sets.get(&1), Some(&vec![3]));

    // Switching to Warrior changes the start node, pruning both main and weapon-set branches.
    state.set_build_header(Some(30), "Warrior", Some("Titan"), None)?;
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
    let game_data = test_data_with_masteries(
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
    let mut state = BuildState::new();
    state.load_game_data(game_data);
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
    state.set_build_header(Some(40), "Marauder", Some("Berserker"), None)?;
    let after_asc = active_spec(state.active_build().ok_or("missing")?).ok_or("spec")?;
    assert!(after_asc.nodes.contains(&entrance));

    // Class switch prunes both the outer socket and the mounted cluster node.
    state.set_build_header(Some(40), "Witch", Some("Necromancer"), None)?;
    let after_class = active_spec(state.active_build().ok_or("missing")?).ok_or("spec")?;
    assert_eq!(after_class.nodes, vec![20, 30]);
    Ok(())
}

#[test]
fn abyssal_lich_shares_the_lich_start_and_passives() -> TestResult {
    let mut witch = test_class(1, "Witch", 1, &["Lich", "Abyssal Lich"]);
    witch["ascendancies"][1]["node_ascendancy"] = json!("Lich");
    let game_data = test_data_with_masteries(
        Game::Poe2,
        "test",
        &[witch],
        &json!([]),
        &[
            test_node(1, "Witch Start", "class_start", &[], &[]),
            asc_node(40, "Lich", "ascendancy_start", "Lich", &[41]),
            asc_node(41, "Eternal Life", "notable", "Lich", &[]),
        ],
        &json!({}),
    )?;
    let mut state = BuildState::new();
    state.load_game_data(game_data);
    state.import_build(
        "<PathOfBuilding2><Build level=\"30\" className=\"Witch\"/>\
         <Tree activeSpec=\"1\"><Spec treeVersion=\"test\" classId=\"1\" ascendClassId=\"0\" nodes=\"1\"/>\
         </Tree></PathOfBuilding2>",
    )?;
    let nodes = |state: &BuildState| -> Result<Vec<u32>, &'static str> {
        let doc = state.active_build().ok_or("missing")?;
        Ok(active_spec(doc).ok_or("spec")?.nodes.clone())
    };

    state.set_build_header(Some(30), "Witch", Some("Abyssal Lich"), None)?;
    assert_eq!(nodes(&state)?, [1, 40]);
    state.toggle_passive_node(41, 0)?;
    // Lich and Abyssal Lich use the same passives, so a switch in each direction keeps them.
    state.set_build_header(Some(30), "Witch", Some("Lich"), None)?;
    assert_eq!(nodes(&state)?, [1, 40, 41]);
    state.set_build_header(Some(30), "Witch", Some("Abyssal Lich"), None)?;
    assert_eq!(nodes(&state)?, [1, 40, 41]);
    state.set_build_header(Some(30), "Witch", None, None)?;
    assert_eq!(nodes(&state)?, [1]);
    Ok(())
}
