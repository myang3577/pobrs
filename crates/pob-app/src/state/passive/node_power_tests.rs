use std::collections::BTreeMap;

use pob_core::Game;
use serde_json::json;

use super::NodePowerCache;
use super::cluster_tests::{CLUSTER_XML, cluster_bundle};
use super::node_power::{
    MAX_POWER_CANDIDATES, MAX_POWER_PATH_POINTS, MAX_POWER_WORKERS, NodePowerCacheKey, PowerSlots,
    finite_stat,
};
use super::node_power_cache::NODE_POWER_CACHE_CAPACITY;
use super::tests::{TestResult, test_bundle, test_class, test_node};
use crate::{
    AppError, AppState, GameBundle, NodePowerResult, PowerStat, SetKind, UnifiedCalcOutput,
};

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

/// Level 20 Marauder with only the start node allocated.
const POE1_XML: &str = "<PathOfBuilding><Build level=\"20\" className=\"Marauder\"/>\
    <Tree activeSpec=\"1\"><Spec classId=\"1\" nodes=\"1\"/></Tree></PathOfBuilding>";

fn poe1_state() -> Result<AppState, Box<dyn std::error::Error>> {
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

    // Main mode cannot anchor on the Set 1 hub.
    assert_eq!(snapshot.candidate_paths(0)?, [] as [Vec<u32>; 0]);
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
    assert!(batch.result(PowerStat::Life).is_none());

    let dps = state.compute_node_power(PowerStat::Dps, 0)?;
    assert_eq!(dps.entries, Vec::new());
    assert_eq!(state.cached_node_power(PowerStat::Dps, 0)?, Some(dps));
    for stat in [PowerStat::Life, PowerStat::Es, PowerStat::Ehp] {
        assert_eq!(state.cached_node_power(stat, 0)?, None, "{stat:?}");
    }
    Ok(())
}

#[test]
fn power_cache_serves_every_stat_after_one_computation() -> TestResult {
    let mut state = poe1_state()?;
    assert_eq!(state.cached_node_power(PowerStat::Life, 0)?, None);

    let life = state.compute_node_power(PowerStat::Life, 0)?;

    let snapshot = state.node_power_snapshot()?;
    for stat in PowerStat::ALL {
        assert_eq!(
            state.cached_node_power(stat, 0)?,
            Some(snapshot.compute(stat, 0)?),
            "{stat:?}"
        );
    }
    assert_eq!(state.compute_node_power(PowerStat::Life, 0)?, life);
    assert!(state.cached_node_power(PowerStat::Life, 1).is_err());
    Ok(())
}

/// Edit of a test build.
type BuildChange = fn(&mut AppState) -> Result<(), AppError>;

fn is_cached(state: &mut AppState) -> Result<bool, AppError> {
    Ok(state.cached_node_power(PowerStat::Life, 0)?.is_some())
}

/// Fills the cache, runs `change`, and returns whether the cache still has the result.
fn cached_after(state: &mut AppState, change: BuildChange) -> Result<bool, AppError> {
    state.compute_node_power(PowerStat::Life, 0)?;
    change(state)?;
    is_cached(state)
}

#[test]
fn every_build_change_invalidates_the_power_cache() -> TestResult {
    let mut state = poe1_state()?;
    let changes: [BuildChange; 9] = [
        |s| s.toggle_passive_node(2, 0).map(drop),
        |s| s.set_config_bool("conditionFullLife".to_owned(), true),
        |s| s.add_skill_group(None, None),
        |s| s.create_set(SetKind::TreeSpec, None, true).map(drop),
        |s| s.undo(),
        |s| s.redo(),
        |s| {
            poe1_bundle()
                .map(|bundle| s.load_bundle(bundle))
                .map_err(|e| AppError::InvalidInput(e.to_string()))
        },
        |s| s.new_build(Game::Poe1),
        |s| s.import_build(POE1_XML).map(drop),
    ];
    for (index, change) in changes.into_iter().enumerate() {
        assert!(!cached_after(&mut state, change)?, "change {index}");
    }
    Ok(())
}

#[test]
fn unchanged_builds_keep_the_power_cache() -> TestResult {
    let mut state = poe1_state()?;
    state.set_config_bool("conditionFullLife".to_owned(), true)?;
    state.compute_node_power(PowerStat::Life, 0)?;

    assert!(state.toggle_passive_node(99, 0).is_err());
    state.set_config_bool("conditionFullLife".to_owned(), true)?;
    state.switch_game(Game::Poe2);
    state.switch_game(Game::Poe1);
    state.mark_saved("saved");
    let snapshot = state.save_snapshot()?;
    assert!(state.mark_saved_snapshot("saved", &snapshot));
    state.forget_saved_name("saved");

    assert!(is_cached(&mut state)?);
    Ok(())
}

#[test]
fn stale_power_batches_are_not_cached() -> TestResult {
    let mut state = poe1_state()?;
    let old_batch = state
        .node_power_snapshot()?
        .compute_batch(PowerStat::Life, 0)?;
    state.toggle_passive_node(2, 0)?;

    state.store_node_power(&old_batch);
    assert!(!is_cached(&mut state)?);

    let fresh = state.compute_node_power(PowerStat::Life, 0)?;
    assert_ne!(old_batch.result(PowerStat::Life), Some(&fresh));
    state.store_node_power(&old_batch);
    assert_eq!(state.cached_node_power(PowerStat::Life, 0)?, Some(fresh));
    assert_eq!(
        state.node_power_cache.get(&old_batch.key, PowerStat::Life),
        None
    );
    Ok(())
}

fn cache_key(revision: u64) -> NodePowerCacheKey {
    NodePowerCacheKey {
        build_generation: 1,
        revision,
        tree_version: "test".to_owned(),
        weapon_set: 0,
    }
}

fn slots_with(stat: PowerStat) -> PowerSlots {
    let mut slots = PowerSlots::default();
    slots[stat.index()] = Some(NodePowerResult {
        stat,
        entries: Vec::new(),
        max_abs_delta: 0.0,
    });
    slots
}

#[test]
fn power_cache_keeps_the_most_recently_used_buckets() -> TestResult {
    let capacity = u64::try_from(NODE_POWER_CACHE_CAPACITY)?;
    let mut cache = NodePowerCache::new();
    for revision in 0..capacity {
        cache.put(cache_key(revision), &slots_with(PowerStat::Life));
    }
    // Reading bucket 0 makes bucket 1 the least recently used.
    assert!(cache.get(&cache_key(0), PowerStat::Life).is_some());
    cache.put(cache_key(capacity), &slots_with(PowerStat::Life));

    assert!(cache.get(&cache_key(1), PowerStat::Life).is_none());
    for revision in (0..=capacity).filter(|&revision| revision != 1) {
        assert!(cache.get(&cache_key(revision), PowerStat::Life).is_some());
    }

    // A second store of a key adds its stats to the bucket.
    assert!(cache.get(&cache_key(0), PowerStat::Dps).is_none());
    cache.put(cache_key(0), &slots_with(PowerStat::Dps));
    assert!(cache.get(&cache_key(0), PowerStat::Dps).is_some());
    assert!(cache.get(&cache_key(0), PowerStat::Life).is_some());
    Ok(())
}
