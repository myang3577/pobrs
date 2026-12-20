use pob_core::Game;
use serde_json::json;

use super::super::cluster_tests::{CLUSTER_XML, cluster_data};
use super::super::tests::{
    TestResult, asc_node, test_class, test_data, test_data_with_masteries, test_node,
};
use super::MAX_POWER_WORKERS;
use crate::{
    BuildError, BuildState, CancelToken, GameData, NodePowerEntry, NodePowerRequest,
    NodePowerResult, NodePowerSnapshot, PowerMetric,
};

/// `PoE` 1 tree: 1 (start) - 2 (+10 life) - 3 (+30 life notable), 1 - 4 (keystone without
/// stats), 6 (unreachable +50 life notable), and 7 (ascendancy node with +20 life).
pub(super) fn poe1_data() -> Result<GameData, Box<dyn std::error::Error>> {
    let mut ascendancy = asc_node(7, "Ascendant", "normal", "Juggernaut", &[]);
    ascendancy["stats"] = json!(["+20 to maximum Life"]);
    test_data(
        Game::Poe1,
        "test",
        &[test_class(1, "Marauder", 1, &["Juggernaut"])],
        &json!([]),
        &[
            test_node(1, "Start", "class_start", &[2, 4], &[]),
            test_node(2, "Path", "normal", &[3], &["+10 to maximum Life"]),
            test_node(3, "Notable", "notable", &[], &["+30 to maximum Life"]),
            test_node(4, "Keystone", "keystone", &[], &[]),
            test_node(6, "Far Notable", "notable", &[], &["+50 to maximum Life"]),
            ascendancy,
        ],
    )
}

/// Level 20 Marauder with the `nodes` allocated.
pub(super) fn poe1_xml(nodes: &str) -> String {
    format!(
        "<PathOfBuilding><Build level=\"20\" className=\"Marauder\"/>\
         <Tree activeSpec=\"1\"><Spec treeVersion=\"test\" classId=\"1\" nodes=\"{nodes}\"/></Tree></PathOfBuilding>"
    )
}

pub(super) fn poe1_state() -> Result<BuildState, Box<dyn std::error::Error>> {
    poe1_state_with("1")
}

fn poe1_state_with(nodes: &str) -> Result<BuildState, Box<dyn std::error::Error>> {
    let mut state = BuildState::new();
    state.load_game_data(poe1_data()?);
    state.import_build(&poe1_xml(nodes))?;
    Ok(state)
}

pub(super) fn life(max_depth: Option<u32>) -> NodePowerRequest {
    NodePowerRequest {
        metric: PowerMetric::Stat("Life".to_owned()),
        max_depth,
        weapon_set: 0,
    }
}

pub(super) fn entry(result: &NodePowerResult, node_id: u32) -> Result<&NodePowerEntry, String> {
    result
        .entries
        .iter()
        .find(|entry| entry.node_id == node_id)
        .ok_or_else(|| format!("node {node_id} has no entry in {:?}", result.entries))
}

pub(super) fn entry_ids(result: &NodePowerResult) -> Vec<u32> {
    result.entries.iter().map(|entry| entry.node_id).collect()
}

pub(super) fn assert_close(actual: f64, expected: f64) {
    assert!((actual - expected).abs() < 1e-9, "{actual} != {expected}");
}

#[test]
fn each_node_gets_the_power_of_the_node_alone_and_of_its_path_per_point() -> TestResult {
    let state = poe1_state()?;
    let doc_before = state.active_build().cloned();

    let result = state
        .node_power_snapshot()?
        .compute(&life(None), &CancelToken::new())?;

    // The keystone has no stats (`modKey == ""`), so it has no power.
    assert_eq!(entry_ids(&result), vec![2, 3, 6, 7]);
    let path = entry(&result, 2)?;
    assert_close(path.power, 10.0);
    assert_eq!(path.points, Some(1));
    assert_close(path.per_point, 10.0);
    // The notable alone gives 30 life; its path of two nodes gives 40.
    let notable = entry(&result, 3)?;
    assert_close(notable.power, 30.0);
    assert_eq!(notable.points, Some(2));
    assert_close(notable.per_point, 20.0);
    assert_eq!(
        (notable.power_text.as_str(), notable.per_point_text.as_str()),
        ("30", "20")
    );
    // No path reaches the far notable: upstream shows "Anoint" and no path power.
    let far = entry(&result, 6)?;
    assert_close(far.power, 50.0);
    assert_eq!(far.points, None);
    assert_close(far.per_point, 0.0);
    assert!(result.entries.iter().all(|entry| !entry.allocated));
    assert!(!result.lower_is_better);

    assert_eq!(state.active_build().cloned(), doc_before);
    assert!(!state.can_undo());
    assert!(!state.is_dirty());
    Ok(())
}

#[test]
fn max_depth_leaves_out_deeper_and_unreachable_nodes() -> TestResult {
    let snapshot = poe1_state()?.node_power_snapshot()?;
    assert_eq!(
        entry_ids(&snapshot.compute(&life(Some(1)), &CancelToken::new())?),
        vec![2]
    );
    assert_eq!(
        entry_ids(&snapshot.compute(&life(Some(2)), &CancelToken::new())?),
        vec![2, 3]
    );
    assert_eq!(
        entry_ids(&snapshot.compute(&life(Some(0)), &CancelToken::new())?),
        Vec::<u32>::new()
    );
    Ok(())
}

#[test]
fn allocated_nodes_get_the_power_of_removing_them_and_their_dependents() -> TestResult {
    let snapshot = poe1_state_with("1,2,3")?.node_power_snapshot()?;

    let result = snapshot.compute(&life(None), &CancelToken::new())?;

    let path = entry(&result, 2)?;
    assert!(path.allocated);
    assert_close(path.power, -10.0);
    // Removing node 2 also removes node 3, which depends on it.
    assert_eq!(path.points, Some(2));
    assert_close(path.per_point, -20.0);
    let notable = entry(&result, 3)?;
    assert!(notable.allocated);
    assert_close(notable.power, -30.0);
    assert_eq!(notable.points, Some(1));
    assert_close(notable.per_point, -30.0);
    Ok(())
}

#[test]
fn offense_defense_measures_unallocated_nodes_only() -> TestResult {
    let snapshot = poe1_state_with("1,2")?.node_power_snapshot()?;
    let request = NodePowerRequest {
        metric: PowerMetric::OffenseDefense,
        max_depth: None,
        weapon_set: 0,
    };

    let result = snapshot.compute(&request, &CancelToken::new())?;

    assert_eq!(entry_ids(&result), vec![3, 6, 7]);
    let notable = entry(&result, 3)?;
    // The build has no damage, so the offense is zero. 30 life over at least 3000 life.
    assert_close(notable.power, 0.0);
    assert_close(notable.defense.ok_or("no defence")?, 30.0 / 3000.0);
    assert_eq!(notable.power_text, "");
    Ok(())
}

/// `PoE` 1 tree: 1 (start) - 2 (notable) - 5 (mastery with effects 11, 12, and 13).
fn mastery_state(nodes: &str, masteries: &str) -> Result<BuildState, Box<dyn std::error::Error>> {
    let mut mastery = test_node(5, "Life Mastery", "mastery", &[], &[]);
    mastery["mastery_effect_ids"] = json!([11, 12, 13]);
    let mut other = test_node(8, "Other Mastery", "mastery", &[], &[]);
    other["mastery_effect_ids"] = json!([13]);
    let game_data = test_data_with_masteries(
        Game::Poe1,
        "test",
        &[test_class(1, "Marauder", 1, &[])],
        &json!([]),
        &[
            test_node(1, "Start", "class_start", &[2, 8], &[]),
            test_node(2, "Notable", "notable", &[5], &["+5 to maximum Life"]),
            mastery,
            other,
        ],
        &json!({
            "11": ["+50 to maximum Life"],
            "12": ["+20 to maximum Life"],
            "13": ["+1 to maximum Life"],
        }),
    )?;
    let mut state = BuildState::new();
    state.load_game_data(game_data);
    state.import_build(&format!(
        "<PathOfBuilding><Build level=\"20\" className=\"Marauder\"/>\
         <Tree activeSpec=\"1\"><Spec treeVersion=\"test\" classId=\"1\" nodes=\"{nodes}\" \
         masteryEffects=\"{masteries}\"/></Tree></PathOfBuilding>"
    ))?;
    Ok(state)
}

fn mastery_entry(result: &NodePowerResult, effect: u32) -> Result<&NodePowerEntry, String> {
    result
        .entries
        .iter()
        .find(|entry| entry.node_id == 5 && entry.mastery_effect == Some(effect))
        .ok_or_else(|| format!("effect {effect} has no entry"))
}

#[test]
fn each_free_effect_of_a_mastery_gets_a_power() -> TestResult {
    let state = mastery_state("1,8", "{8,13}")?;

    let result = state
        .node_power_snapshot()?
        .compute(&life(None), &CancelToken::new())?;

    let best = mastery_entry(&result, 11)?;
    assert_close(best.power, 50.0);
    // The path is the notable and the mastery with the effect.
    assert_eq!(best.points, Some(2));
    assert_close(best.per_point, 55.0 / 2.0);
    assert_close(mastery_entry(&result, 12)?.power, 20.0);
    // The other mastery uses effect 13.
    assert!(mastery_entry(&result, 13).is_err());
    Ok(())
}

#[test]
fn an_allocated_mastery_gets_the_power_of_its_selected_effect() -> TestResult {
    let state = mastery_state("1,2,5", "{5,12}")?;

    let result = state
        .node_power_snapshot()?
        .compute(&life(None), &CancelToken::new())?;

    let selected = mastery_entry(&result, 12)?;
    assert!(selected.allocated);
    assert_close(selected.power, -20.0);
    assert!(mastery_entry(&result, 11).is_err());
    // Removing the notable also removes the mastery.
    let notable = entry(&result, 2)?;
    assert_eq!(notable.points, Some(2));
    assert_close(notable.per_point, -25.0 / 2.0);
    Ok(())
}

#[test]
fn power_needs_loaded_data_and_a_valid_weapon_set() -> TestResult {
    assert!(BuildState::new().node_power_snapshot().is_err());
    let snapshot = poe1_state()?.node_power_snapshot()?;
    let with_set = |weapon_set| NodePowerRequest {
        weapon_set,
        ..life(None)
    };
    assert!(
        snapshot.compute(&with_set(1), &CancelToken::new()).is_err(),
        "PoE 1 has no weapon sets"
    );
    assert!(snapshot.compute(&with_set(3), &CancelToken::new()).is_err());
    Ok(())
}

/// `PoE` 2 state with a Sorceress start at node 1, `tree` nodes, and allocated `nodes`.
pub(super) fn poe2_state_with(
    tree: &[serde_json::Value],
    nodes: &str,
    weapon_sets: &str,
) -> Result<BuildState, Box<dyn std::error::Error>> {
    let game_data = test_data(
        Game::Poe2,
        "test",
        &[test_class(1, "Sorceress", 1, &[])],
        &json!([]),
        tree,
    )?;
    let mut state = BuildState::new();
    state.load_game_data(game_data);
    state.import_build(&format!(
        "<PathOfBuilding2><Build level=\"20\" className=\"Sorceress\"/>\
         <Tree activeSpec=\"1\"><Spec treeVersion=\"test\" classId=\"1\" nodes=\"{nodes}\">{weapon_sets}</Spec>\
         </Tree></PathOfBuilding2>"
    ))?;
    Ok(state)
}

/// `PoE` 2 tree: 1 (start) - 2 (Set 1) - 3 (jewel socket) - 4 (notable), and the longer route
/// 2 - 5 - 6 - 4 around the socket.
fn poe2_socket_state() -> Result<BuildState, Box<dyn std::error::Error>> {
    let tree = [
        test_node(1, "Start", "class_start", &[2], &[]),
        test_node(2, "Hub", "normal", &[3, 5], &["+5 to Intelligence"]),
        test_node(3, "Socket", "jewel_socket", &[4], &[]),
        test_node(4, "Notable", "notable", &[], &["+30 to maximum Life"]),
        test_node(5, "Detour A", "normal", &[6], &[]),
        test_node(6, "Detour B", "normal", &[4], &[]),
    ];
    poe2_state_with(&tree, "1,2", "<WeaponSet1 nodes=\"2\"/>")
}

fn in_set(weapon_set: u32) -> NodePowerRequest {
    NodePowerRequest {
        weapon_set,
        ..life(None)
    }
}

#[test]
fn weapon_set_paths_go_around_unallocated_jewel_sockets() -> TestResult {
    let snapshot = poe2_socket_state()?.node_power_snapshot()?;

    // The socket must stay on the main tree, so the Set 1 path goes around it.
    let set1 = snapshot.compute(&in_set(1), &CancelToken::new())?;
    assert_eq!(entry(&set1, 4)?.points, Some(3));
    // Main mode starts from every allocated node, so its path goes from the Set 1 hub through
    // the socket.
    let main = snapshot.compute(&in_set(0), &CancelToken::new())?;
    assert_eq!(entry(&main, 4)?.points, Some(2));
    Ok(())
}

#[test]
fn weapon_set_paths_do_not_cross_an_unallocated_keystone() -> TestResult {
    let tree = [
        test_node(1, "Start", "class_start", &[2], &[]),
        test_node(2, "Keystone", "keystone", &[3], &["+5 to Intelligence"]),
        test_node(3, "Notable", "notable", &[], &["+5 to Intelligence"]),
    ];
    let snapshot = poe2_state_with(&tree, "1", "")?.node_power_snapshot()?;
    assert_eq!(
        entry(&snapshot.compute(&in_set(1), &CancelToken::new())?, 3)?.points,
        None
    );
    assert_eq!(
        entry(&snapshot.compute(&in_set(0), &CancelToken::new())?, 3)?.points,
        Some(2)
    );
    Ok(())
}

fn cluster_snapshot() -> Result<NodePowerSnapshot, Box<dyn std::error::Error>> {
    let mut state = BuildState::new();
    state.load_game_data(cluster_data()?);
    // A notable replaces the jewel sockets of the shared cluster jewel.
    state.import_build(&CLUSTER_XML.replace(
        "2 Added Passive Skills are Jewel Sockets",
        "1 Added Passive Skill is Feed the Fury",
    ))?;
    Ok(state.node_power_snapshot()?)
}

#[test]
fn cluster_jewel_nodes_have_their_cluster_path() -> TestResult {
    let result = cluster_snapshot()?.compute(&life(None), &CancelToken::new())?;
    let cluster: Vec<&NodePowerEntry> = result
        .entries
        .iter()
        .filter(|entry| entry.node_id >= crate::evaluate::CLUSTER_NODE_ID_MIN)
        .collect();
    assert_ne!(cluster.len(), 0);
    assert!(cluster.iter().all(|entry| entry.points.is_some()));
    Ok(())
}

#[test]
fn parallel_power_matches_sequential_evaluation() -> TestResult {
    let cases = [
        (poe1_state_with("1,2")?.node_power_snapshot()?, 0),
        (cluster_snapshot()?, 0),
        (poe2_socket_state()?.node_power_snapshot()?, 1),
    ];
    for (snapshot, weapon_set) in cases {
        for metric in [
            PowerMetric::OffenseDefense,
            PowerMetric::Stat("Life".to_owned()),
        ] {
            let request = NodePowerRequest {
                metric,
                max_depth: None,
                weapon_set,
            };
            let sequential = snapshot.compute_on(&request, 1, &CancelToken::new())?;
            let parallel = snapshot.compute_on(&request, MAX_POWER_WORKERS, &CancelToken::new())?;
            assert_eq!(sequential, parallel, "{request:?}");
        }
    }
    Ok(())
}

#[test]
fn poe2_max_hit_power_stats_compute_ehp() -> TestResult {
    let tree = [
        test_node(1, "Start", "class_start", &[2], &[]),
        test_node(2, "Vigor", "notable", &[], &["+50 to maximum Life"]),
    ];
    let snapshot = poe2_state_with(&tree, "1", "")?.node_power_snapshot()?;
    for stat in [
        "PhysicalMaximumHitTaken",
        "LightningMaximumHitTaken",
        "ColdMaximumHitTaken",
        "FireMaximumHitTaken",
        "ChaosMaximumHitTaken",
    ] {
        let result = snapshot.compute(
            &NodePowerRequest {
                metric: PowerMetric::Stat(stat.to_owned()),
                max_depth: None,
                weapon_set: 0,
            },
            &CancelToken::new(),
        )?;
        assert!(
            entry(&result, 2)?.power > 0.0,
            "expected positive {stat} power for +50 Life node"
        );
    }
    Ok(())
}

#[test]
fn canceled_power_stops_with_an_error() -> TestResult {
    let snapshot = poe1_state_with("1,2")?.node_power_snapshot()?;
    let cancel = CancelToken::new();
    cancel.cancel();
    let result = snapshot.compute(&life(None), &cancel);
    assert!(matches!(result, Err(BuildError::Canceled)), "{result:?}");
    assert!(snapshot.compute(&life(None), &CancelToken::new()).is_ok());
    Ok(())
}

#[test]
fn poe2_skips_unreachable_ascendancy_nodes() -> TestResult {
    let mut ascendancy = asc_node(7, "Ascendancy Notable", "notable", "Stormweaver", &[]);
    ascendancy["stats"] = json!(["+20 to maximum Life"]);
    let tree = [
        test_node(1, "Start", "class_start", &[2], &[]),
        test_node(2, "Path", "normal", &[], &["+10 to maximum Life"]),
        test_node(6, "Far Notable", "notable", &[], &["+50 to maximum Life"]),
        ascendancy,
    ];
    let snapshot = poe2_state_with(&tree, "1", "")?.node_power_snapshot()?;
    let result = snapshot.compute(&life(None), &CancelToken::new())?;
    assert_eq!(entry(&result, 6)?.points, None);
    assert_eq!(entry_ids(&result), vec![2, 6]);
    Ok(())
}
