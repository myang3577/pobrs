use std::collections::BTreeMap;

use pob_core::Game;
use serde_json::json;

use super::cluster_tests::{CLUSTER_XML, cluster_bundle};
use super::node_power::{MAX_POWER_PATH_POINTS, finite_stat};
use super::tests::{TestResult, test_bundle, test_class, test_node};
use crate::{AppState, GameBundle, NodePowerResult, PowerStat, UnifiedCalcOutput};

/// First node of a chain from the start that ends with a notable past the path limit.
const CHAIN_START: u32 = 20;

/// `PoE` 1 tree: 1 (start) - 2 (life) - 3 (life notable), 1 - 4 (keystone), 1 - 5 (mastery),
/// 6 (unreachable notable), and 1 - 20 - ... - a notable past the path limit.
fn poe1_bundle() -> Result<GameBundle, Box<dyn std::error::Error>> {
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

fn poe1_state() -> Result<AppState, Box<dyn std::error::Error>> {
    let mut state = AppState::new();
    state.load_bundle(poe1_bundle()?);
    state.import_build(
        "<PathOfBuilding><Build level=\"20\" className=\"Marauder\"/>\
         <Tree activeSpec=\"1\"><Spec classId=\"1\" nodes=\"1\"/></Tree></PathOfBuilding>",
    )?;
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
    let output = UnifiedCalcOutput {
        game: Game::Poe1,
        stats: BTreeMap::from([
            ("TotalEHP".to_owned(), f64::NAN),
            ("Life".to_owned(), f64::INFINITY),
            ("TotalDPS".to_owned(), 12.5),
        ]),
        flags: BTreeMap::new(),
        strings: BTreeMap::new(),
        warnings: Vec::new(),
        group_spirit_reservations: None,
    };
    assert_eq!(finite_stat(&output, PowerStat::Ehp.output_key()), None);
    assert_eq!(finite_stat(&output, PowerStat::Life.output_key()), None);
    assert_eq!(finite_stat(&output, PowerStat::Es.output_key()), None);
    assert_eq!(
        finite_stat(&output, PowerStat::Dps.output_key()),
        Some(12.5)
    );
}

/// `PoE` 2 tree: 1 (start) - 2 - 3 - 12 (keystone), and 1 - 7 (keystone).
fn poe2_state(nodes: &str, weapon_sets: &str) -> Result<AppState, Box<dyn std::error::Error>> {
    let bundle = test_bundle(
        Game::Poe2,
        "test",
        &[test_class(1, "Sorceress", 1, &[])],
        &json!([]),
        &[
            test_node(1, "Start", "class_start", &[2, 7], &[]),
            test_node(2, "Hub", "normal", &[3], &["+5 to Intelligence"]),
            test_node(3, "Top", "normal", &[12], &["+5 to Intelligence"]),
            test_node(7, "Keystone", "keystone", &[], &[]),
            test_node(12, "Remote Keystone", "keystone", &[], &[]),
        ],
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

#[test]
fn weapon_set_power_uses_the_weapon_set_allocation_rules() -> TestResult {
    let state = poe2_state("1,2,3", "<WeaponSet1 nodes=\"3\"/>")?;
    let snapshot = state.node_power_snapshot()?;

    // Main mode cannot anchor on the Set 1 node 3, so keystone 12 is out of reach.
    let main = snapshot.compute(PowerStat::Life, 0)?;
    assert_eq!(entry_ids(&main), vec![7]);
    assert_eq!(snapshot.candidate_paths(0)?, vec![vec![7]]);

    // In Set 1 a keystone must reach a main anchor on the main graph, so 12 stays excluded.
    let set1 = snapshot.compute(PowerStat::Life, 1)?;
    assert_eq!(entry_ids(&set1), vec![7]);
    assert_eq!(snapshot.candidate_paths(1)?, vec![vec![7], vec![12]]);
    let keystone = &set1.entries[0];
    let expected = preview_delta(&state, &[7], 1, "Life");
    assert!((keystone.delta - expected).abs() < 1e-9);
    assert!(!state.can_undo());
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
