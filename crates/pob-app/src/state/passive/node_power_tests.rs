use pob_core::Game;
use serde_json::json;

use super::cluster_tests::{CLUSTER_XML, cluster_bundle};
use super::node_power::{
    MAX_POWER_CANDIDATES, MAX_POWER_PATH_POINTS, MAX_POWER_WORKERS, finite_stat,
};
use super::node_power_types::read_resolved;
use super::tests::{TestResult, test_bundle, test_class, test_node};
use crate::{AppState, GameBundle, NodePowerResult, PowerStat, UnifiedCalcOutput, evaluate_build};

/// First node of a chain from the start that ends with a notable past the path limit.
const CHAIN_START: u32 = 20;

/// `PoE` 1 tree: 1 (start) - 2 (life) - 3 (life notable), 1 - 4 (keystone), 1 - 5 (mastery),
/// 6 (unreachable notable), and 1 - 20 - ... - a notable past the path limit.
pub(super) fn poe1_bundle() -> Result<GameBundle, Box<dyn std::error::Error>> {
    let chain_end = CHAIN_START + u32::try_from(MAX_POWER_PATH_POINTS)?;
    let mut nodes = vec![
        test_node(1, "Start", "class_start", &[2, 4, 5, CHAIN_START], &[]),
        test_node(2, "Path", "normal", &[3], &["+10 to maximum Life"]),
        test_node(3, "Notable", "notable", &[], &["+30 to maximum Life"]),
        test_node(4, "Keystone", "keystone", &[], &[]),
        test_node(5, "Mastery", "mastery", &[], &[]),
        test_node(6, "Far Notable", "notable", &[], &["+50 to maximum Life"]),
    ];
    nodes.extend(
        (CHAIN_START..chain_end).map(|id| test_node(id, "Chain", "normal", &[id + 1], &[])),
    );
    nodes.push(test_node(chain_end, "Chain End", "notable", &[], &[]));
    test_bundle(
        Game::Poe1,
        "test",
        &[test_class(1, "Marauder", 1, &[])],
        &json!([]),
        &nodes,
    )
}

/// Level 20 Marauder with only the start node allocated.
pub(super) const POE1_XML: &str = "<PathOfBuilding><Build level=\"20\" className=\"Marauder\"/>\
    <Tree activeSpec=\"1\"><Spec classId=\"1\" nodes=\"1\"/></Tree></PathOfBuilding>";

pub(super) fn poe1_state() -> Result<AppState, Box<dyn std::error::Error>> {
    let mut state = AppState::new();
    state.load_bundle(poe1_bundle()?);
    state.import_build(POE1_XML)?;
    Ok(state)
}

fn entry_ids(result: &NodePowerResult) -> Vec<u32> {
    result.entries.iter().map(|entry| entry.node_id).collect()
}

fn preview_delta(state: &AppState, path: &[u32], weapon_set: u32, stat: &str) -> f64 {
    state
        .preview_nodes_allocation(path, weapon_set)
        .ok()
        .and_then(|preview| preview.deltas.into_iter().find(|delta| delta.stat == stat))
        .map_or(0.0, |delta| delta.delta)
}

#[test]
fn power_deltas_match_path_previews_and_exclude_unreachable_nodes() -> TestResult {
    let state = poe1_state()?;
    let doc_before = state.active_build().cloned();
    let snapshot = state.node_power_snapshot()?;

    let result = snapshot.compute(PowerStat::Life, 0)?;

    assert_eq!(result.stat, PowerStat::Life);
    assert_eq!(
        entry_ids(&result),
        vec![3, 4],
        "mastery, far, and chain-end are excluded"
    );
    let notable = &result.entries[0];
    assert_eq!(notable.points, 2);
    let expected = preview_delta(&state, &[2, 3], 0, "Life");
    assert!(expected > 0.0);
    assert!((notable.delta - expected).abs() < 1e-9);
    assert!((result.max_abs_delta - expected).abs() < 1e-9);
    let baseline = evaluate_build(state.active_build().ok_or("no build")?, &poe1_bundle()?)?;
    assert_eq!(Some(result.baseline_value), baseline.stat("Life"));
    assert_eq!(result.entries[1].points, 1);
    assert!(result.entries[1].delta.abs() < 1e-9);

    assert_eq!(state.active_build().cloned(), doc_before);
    assert!(!state.can_undo());
    assert!(!state.is_dirty());
    Ok(())
}

#[test]
fn power_needs_loaded_data_and_a_valid_weapon_set() -> TestResult {
    assert!(AppState::new().node_power_snapshot().is_err());
    let snapshot = poe1_state()?.node_power_snapshot()?;
    assert!(
        snapshot.compute(PowerStat::Life, 1).is_err(),
        "PoE 1 has no weapon sets"
    );
    assert!(snapshot.compute(PowerStat::Life, 3).is_err());
    Ok(())
}

#[test]
fn missing_and_non_finite_stats_have_no_value() {
    let output = UnifiedCalcOutput::poe1_stats([
        ("TotalEHP", f64::NAN),
        ("Life", f64::INFINITY),
        ("TotalDPS", 12.5),
        ("FireMaximumHitTaken", 800.0),
    ]);
    assert_eq!(finite_stat(&output, "TotalEHP"), None);
    assert_eq!(finite_stat(&output, "Life"), None);
    assert_eq!(finite_stat(&output, "EnergyShield"), None);
    assert_eq!(finite_stat(&output, "TotalDPS"), Some(12.5));
    assert_eq!(
        PowerStat::resolve_all(&output),
        [
            Some(("TotalDPS", 12.5)),
            Some(("TotalDPS", 12.5)),
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            Some(("FireMaximumHitTaken", 800.0)),
            None
        ],
        "combined DPS falls back to total DPS"
    );
}

#[test]
fn combined_dps_prefers_its_own_output() {
    let output = UnifiedCalcOutput::poe1_stats([
        ("TotalDPS", 12.5),
        ("CombinedDPS", 20.0),
        ("FullDPS", 30.0),
    ]);
    assert_eq!(
        PowerStat::CombinedDps.resolve(&output),
        Some(("CombinedDPS", 20.0))
    );
    assert_eq!(PowerStat::FullDps.resolve(&output), Some(("FullDPS", 30.0)));
}

#[test]
fn non_finite_combined_dps_does_not_fall_back_and_zero_is_positive() {
    let output = UnifiedCalcOutput::poe1_stats([
        ("CombinedDPS", f64::NAN),
        ("TotalDPS", 12.5),
        ("Life", -0.0),
    ]);
    assert_eq!(PowerStat::CombinedDps.resolve(&output), None);
    let life = PowerStat::Life.resolve(&output).ok_or("life is missing");
    assert_eq!(life.map(|(_, value)| value.is_sign_positive()), Ok(true));
}

#[test]
fn skill_damage_counts_the_minion_of_the_main_skill() {
    let baseline = UnifiedCalcOutput::poe1_stats([
        ("TotalDPS", 1.0),
        ("CombinedDPS", 2.0),
        ("FullDPS", 40.0),
        ("Life", 100.0),
        ("Minion.TotalDPS", 10.0),
        ("Minion.CombinedDPS", 20.0),
        ("Minion.FullDPS", 30.0),
        ("Minion.Life", 500.0),
    ]);
    let resolved = PowerStat::resolve_all(&baseline);
    let value = |stat: PowerStat| resolved[stat.index()].map(|(_, value)| value);
    assert_eq!(value(PowerStat::Dps), Some(11.0));
    assert_eq!(value(PowerStat::CombinedDps), Some(22.0));
    assert_eq!(value(PowerStat::FullDps), Some(40.0));
    assert_eq!(value(PowerStat::Life), Some(100.0));

    let candidate =
        UnifiedCalcOutput::poe1_stats([("CombinedDPS", 0.0), ("Minion.CombinedDPS", 35.0)]);
    let after = read_resolved(&candidate, &resolved);
    assert_eq!(after[PowerStat::CombinedDps.index()], Some(35.0));
    assert_eq!(after[PowerStat::Dps.index()], None);
}

#[test]
fn candidates_read_the_key_that_the_baseline_resolved() {
    let fallback = PowerStat::resolve_all(&UnifiedCalcOutput::poe1_stats([("TotalDPS", 10.0)]));
    let primary = PowerStat::resolve_all(&UnifiedCalcOutput::poe1_stats([
        ("CombinedDPS", 20.0),
        ("TotalDPS", 10.0),
    ]));
    let combined = PowerStat::CombinedDps.index();

    let gains_primary = UnifiedCalcOutput::poe1_stats([("CombinedDPS", 50.0), ("TotalDPS", 11.0)]);
    assert_eq!(
        read_resolved(&gains_primary, &fallback)[combined],
        Some(11.0),
        "a fallback baseline keeps reading total DPS"
    );
    let drops_primary = UnifiedCalcOutput::poe1_stats([("TotalDPS", 11.0)]);
    assert_eq!(
        read_resolved(&drops_primary, &primary)[combined],
        None,
        "a primary baseline never reads the fallback"
    );
}

/// `PoE` 2 state with a Sorceress start at node 1, `tree` nodes, and allocated `nodes`.
fn poe2_state_with(
    tree: &[serde_json::Value],
    nodes: &str,
    weapon_sets: &str,
) -> Result<AppState, Box<dyn std::error::Error>> {
    let bundle = test_bundle(
        Game::Poe2,
        "test",
        &[test_class(1, "Sorceress", 1, &[])],
        &json!([]),
        tree,
    )?;
    let mut state = AppState::new();
    state.load_bundle(bundle);
    state.import_build(&format!(
        "<PathOfBuilding2><Build level=\"20\" className=\"Sorceress\"/>\
         <Tree activeSpec=\"1\"><Spec classId=\"1\" nodes=\"{nodes}\">{weapon_sets}</Spec>\
         </Tree></PathOfBuilding2>"
    ))?;
    Ok(state)
}

/// `PoE` 2 tree: 1 (start) - 2 - 3 - 12 (keystone), and 1 - 7 (keystone).
fn poe2_state(nodes: &str, weapon_sets: &str) -> Result<AppState, Box<dyn std::error::Error>> {
    let tree = [
        test_node(1, "Start", "class_start", &[2, 7], &[]),
        test_node(2, "Hub", "normal", &[3], &["+5 to Intelligence"]),
        test_node(3, "Top", "normal", &[12], &["+5 to Intelligence"]),
        test_node(7, "Keystone", "keystone", &[], &[]),
        test_node(12, "Remote Keystone", "keystone", &[], &[]),
    ];
    poe2_state_with(&tree, nodes, weapon_sets)
}

#[test]
fn weapon_set_power_uses_the_weapon_set_allocation_rules() -> TestResult {
    let state = poe2_state("1,2,3", "<WeaponSet1 nodes=\"3\"/>")?;
    let snapshot = state.node_power_snapshot()?;

    // Main mode cannot anchor on the Set 1 node 3, so keystone 12 is out of reach.
    let main = snapshot.compute(PowerStat::Life, 0)?;
    assert_eq!(entry_ids(&main), vec![7]);
    assert_eq!(snapshot.candidate_paths(0)?, vec![vec![7]]);

    // In Set 1 a keystone must reach a main anchor on the main graph, so 12 is no candidate.
    let set1 = snapshot.compute(PowerStat::Life, 1)?;
    assert_eq!(entry_ids(&set1), vec![7]);
    assert_eq!(snapshot.candidate_paths(1)?, vec![vec![7]]);
    let keystone = &set1.entries[0];
    let expected = preview_delta(&state, &[7], 1, "Life");
    assert!((keystone.delta - expected).abs() < 1e-9);
    assert!(!state.can_undo());
    Ok(())
}

/// `PoE` 2 tree: 1 (start) - 2 (Set 1) - 3 (jewel socket) - 4 (notable), and the longer route
/// 2 - 5 - 6 - 4 around the socket.
fn poe2_socket_state() -> Result<AppState, Box<dyn std::error::Error>> {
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

#[test]
fn weapon_set_power_routes_around_unallocated_jewel_sockets() -> TestResult {
    let state = poe2_socket_state()?;
    let snapshot = state.node_power_snapshot()?;

    // The socket must stay on the main tree, so the Set 1 path goes around it.
    assert_eq!(snapshot.candidate_paths(1)?, vec![vec![5, 6, 4]]);
    let set1 = snapshot.compute(PowerStat::Life, 1)?;
    assert_eq!(entry_ids(&set1), vec![4]);
    assert_eq!(set1.entries[0].points, 3);
    let expected = preview_delta(&state, &[5, 6, 4], 1, "Life");
    assert!(expected > 0.0);
    assert!((set1.entries[0].delta - expected).abs() < 1e-9);

    // Main mode cannot anchor on the Set 1 hub, so no candidate is evaluated.
    assert_eq!(snapshot.candidate_paths(0)?, [] as [Vec<u32>; 0]);
    assert_eq!(snapshot.compute(PowerStat::Life, 0)?.entries, Vec::new());
    Ok(())
}

#[test]
fn weapon_set_power_does_not_cross_an_unallocated_keystone() -> TestResult {
    let tree = [
        test_node(1, "Start", "class_start", &[2], &[]),
        test_node(2, "Keystone", "keystone", &[3], &[]),
        test_node(3, "Notable", "notable", &[], &[]),
    ];
    let snapshot = poe2_state_with(&tree, "1", "")?.node_power_snapshot()?;
    assert_eq!(snapshot.candidate_paths(1)?, vec![vec![2]]);
    assert_eq!(snapshot.candidate_paths(0)?, vec![vec![2], vec![2, 3]]);
    Ok(())
}

/// First ID of the notables next to the start in the candidate limit tree.
const NEAR_NOTABLE_START: u32 = 1000;

#[test]
fn candidate_limit_keeps_the_nearest_candidates() -> TestResult {
    let near_end = NEAR_NOTABLE_START + u32::try_from(MAX_POWER_CANDIDATES)?;
    let mut start_edges = vec![2];
    start_edges.extend(NEAR_NOTABLE_START..near_end);
    let mut nodes = vec![
        test_node(1, "Start", "class_start", &start_edges, &[]),
        test_node(2, "Path", "normal", &[3], &[]),
        test_node(3, "Far Notable", "notable", &[], &[]),
    ];
    nodes.extend(
        (NEAR_NOTABLE_START..near_end).map(|id| test_node(id, "Near", "notable", &[], &[])),
    );
    let mut state = AppState::new();
    state.load_bundle(test_bundle(
        Game::Poe1,
        "test",
        &[test_class(1, "Marauder", 1, &[])],
        &json!([]),
        &nodes,
    )?);
    state.import_build(POE1_XML)?;

    let paths = state.node_power_snapshot()?.candidate_paths(0)?;

    assert_eq!(paths.len(), MAX_POWER_CANDIDATES);
    assert!(paths.iter().all(|path| path.len() == 1));
    assert!(
        !paths.iter().any(|path| path.contains(&3)),
        "far notable is cut"
    );
    Ok(())
}

#[test]
fn cluster_notables_are_candidates_with_their_cluster_path() -> TestResult {
    let mut state = AppState::new();
    state.load_bundle(cluster_bundle()?);
    // A notable replaces the jewel sockets of the shared cluster jewel.
    state.import_build(&CLUSTER_XML.replace(
        "2 Added Passive Skills are Jewel Sockets",
        "1 Added Passive Skill is Feed the Fury",
    ))?;
    let snapshot = state.node_power_snapshot()?;

    let paths = snapshot.candidate_paths(0)?;
    let [path] = paths.as_slice() else {
        return Err(format!("expected one cluster notable path, got {paths:?}").into());
    };
    let notable = *path.last().ok_or("empty path")?;
    assert!(
        path.iter()
            .all(|&id| id >= crate::evaluate::CLUSTER_NODE_ID_MIN)
    );

    let result = snapshot.compute(PowerStat::Life, 0)?;
    assert_eq!(entry_ids(&result), vec![notable]);
    assert_eq!(result.entries[0].points, path.len());
    let expected = preview_delta(&state, path, 0, "Life");
    assert!((result.entries[0].delta - expected).abs() < 1e-9);
    Ok(())
}

#[test]
fn parallel_power_matches_sequential_evaluation() -> TestResult {
    let mut cluster = AppState::new();
    cluster.load_bundle(cluster_bundle()?);
    cluster.import_build(&CLUSTER_XML.replace(
        "2 Added Passive Skills are Jewel Sockets",
        "1 Added Passive Skill is Feed the Fury",
    ))?;
    let cases = [(poe1_state()?, 0), (cluster, 0), (poe2_socket_state()?, 1)];
    for (state, weapon_set) in cases {
        let snapshot = state.node_power_snapshot()?;
        for stat in PowerStat::ALL {
            let sequential = snapshot.compute_batch_on(stat, weapon_set, 1)?;
            let parallel = snapshot.compute_batch_on(stat, weapon_set, MAX_POWER_WORKERS)?;
            assert_eq!(sequential.results, parallel.results, "{stat:?}");
            assert_eq!(
                Some(&snapshot.compute(stat, weapon_set)?),
                parallel.result(stat)
            );
        }
    }
    Ok(())
}

#[test]
fn power_batch_holds_every_stat_of_a_finite_baseline() -> TestResult {
    let state = poe1_state()?;
    let snapshot = state.node_power_snapshot()?;

    let batch = snapshot.compute_batch(PowerStat::Life, 0)?;

    for stat in PowerStat::ALL {
        let result = batch.result(stat).ok_or("stat is missing")?;
        assert_eq!(result.stat, stat);
        assert_eq!(
            Some(result),
            snapshot.compute_batch(stat, 0)?.result(stat),
            "{stat:?} matches its own request"
        );
    }
    let es = batch.result(PowerStat::Es).ok_or("es is missing")?;
    assert_eq!(entry_ids(es), vec![3, 4]);
    Ok(())
}

#[test]
fn missing_baseline_calculates_only_the_requested_stat() -> TestResult {
    let mut state = poe1_state()?;
    // The test build has no skill, so it has no `TotalDPS`.
    let batch = state
        .node_power_snapshot()?
        .compute_batch(PowerStat::Dps, 0)?;
    assert_eq!(
        batch.result(PowerStat::Dps).map(|r| r.entries.len()),
        Some(0)
    );

    let dps = state.compute_node_power(PowerStat::Dps, 0)?;
    assert_eq!(dps.entries, Vec::new());
    assert!(dps.baseline_value.abs() < f64::EPSILON);
    assert_eq!(state.cached_node_power(PowerStat::Dps, 0)?, Some(dps));
    for stat in PowerStat::ALL
        .into_iter()
        .filter(|&stat| stat != PowerStat::Dps)
    {
        assert!(batch.result(stat).is_none(), "{stat:?} is not calculated");
        assert_eq!(state.cached_node_power(stat, 0)?, None, "{stat:?}");
    }
    Ok(())
}
