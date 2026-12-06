//! Tests for desktop passive tree viewport, toggle, weapon-set, refund preview, anoint ranking,
//! tree URL, and spec compare commands.

use pob_app::{AnointRankResult, NodePowerResult, PowerStat, SetKind};
use pob_core::Game;

use crate::tests::{loaded_state, test_bundle_internal, test_state};

type TestResult = Result<(), Box<dyn std::error::Error>>;

#[test]
fn tree_viewport_data_requires_loaded_bundle() -> TestResult {
    let state = test_state();
    assert_eq!(state.tree_viewport_data(Game::Poe1), Ok(None));

    state.lock()?.load_bundle(test_bundle_internal(Game::Poe1)?);
    assert_eq!(state.tree_viewport_data(Game::Poe2), Ok(None));
    assert!(state.tree_viewport_data(Game::Poe1)?.is_some());
    Ok(())
}

#[test]
fn tree_viewport_data_positions_nodes_and_skips_proxy_nodes() -> TestResult {
    let state = test_state();
    state.lock()?.load_bundle(test_bundle_internal(Game::Poe1)?);
    let graph = state
        .tree_viewport_data(Game::Poe1)?
        .ok_or("missing tree graph")?;

    assert_eq!(graph.version, "test");
    let ids: Vec<u32> = graph.nodes.iter().map(|n| n.id).collect();
    assert_eq!(ids, vec![1, 2]);
    assert_eq!(graph.edges, vec![[1, 2]]);
    // Orbit 0 sits on the group centre. Orbit 1 index 0 is straight up (smaller y).
    assert_eq!((graph.nodes[0].x, graph.nodes[0].y), (100.0, 200.0));
    assert!((graph.nodes[1].x - 100.0).abs() < 1e-9);
    assert!((graph.nodes[1].y - 118.0).abs() < 1e-9);
    assert_eq!(graph.nodes[1].stats, vec!["+10 to Strength".to_owned()]);
    Ok(())
}

#[test]
fn toggle_passive_node_updates_allocation_and_stats() -> TestResult {
    let state = loaded_state()?;
    let before = state.build_view()?.ok_or("missing build view")?;
    assert_eq!(before.allocated_nodes, vec![1, 2]);

    let added = state.toggle_passive_node(3, 0)?;
    assert_eq!(added.allocated_nodes, vec![1, 2, 3]);
    assert!(added.evaluated);

    let preview = state.preview_node_toggle(2, 0)?;
    assert!(!preview.allocated);
    assert_eq!(preview.removed_nodes, vec![2, 3]);

    let removed = state.toggle_passive_node(2, 0)?;
    assert_eq!(
        removed.allocated_nodes,
        vec![1],
        "node 3 loses its link and goes too"
    );
    assert!(
        state
            .toggle_passive_node(1, 0)
            .is_err_and(|e| e.contains("start"))
    );
    assert!(
        state
            .toggle_passive_node(99, 0)
            .is_err_and(|e| e.contains("99"))
    );
    assert!(state.toggle_passive_node(2, 1).is_err());
    Ok(())
}

#[test]
fn desktop_poe2_weapon_set_allocation_updates_view() -> TestResult {
    let state = test_state();
    state.import_build(
        "<PathOfBuilding2><Build level=\"12\" className=\"Marauder\" mainSocketGroup=\"1\"/>\
         <Tree activeSpec=\"1\"><Spec classId=\"1\" nodes=\"1\"/></Tree></PathOfBuilding2>",
    )?;
    state.lock()?.load_bundle(test_bundle_internal(Game::Poe2)?);

    let after = state.allocate_passive_nodes(&[2, 3], 1)?;
    assert_eq!(after.allocated_nodes, vec![1, 2, 3]);
    assert_eq!(after.weapon_set1_nodes, vec![2, 3]);
    assert_eq!(after.weapon_set2_nodes, Vec::<u32>::new());

    let promoted = state.allocate_passive_nodes(&[2, 3], 0)?;
    assert_eq!(promoted.weapon_set1_nodes, Vec::<u32>::new());
    Ok(())
}

#[test]
fn node_power_matches_the_path_preview_without_changing_the_build() -> TestResult {
    let state = loaded_state()?;
    state.toggle_passive_node(2, 0)?;
    let before = state.build_view()?;

    let power = state.compute_node_power(serde_json::from_str("\"life\"")?, 0)?;

    let ids: Vec<u32> = power.entries.iter().map(|entry| entry.node_id).collect();
    assert_eq!(ids, vec![2]);
    let preview = state.preview_nodes_allocation(&[2], 0)?;
    let expected = preview
        .deltas
        .iter()
        .find(|delta| delta.stat == "Life")
        .map_or(0.0, |delta| delta.delta);
    assert!((power.entries[0].delta - expected).abs() < 1e-9);
    assert_eq!(power.entries[0].points, 1);
    assert_eq!(state.build_view()?, before);
    assert!(state.compute_node_power(PowerStat::Dps, 1).is_err());
    Ok(())
}

#[test]
fn node_power_is_cached_for_every_stat_until_the_build_changes() -> TestResult {
    let state = loaded_state()?;
    let cached = |stat| -> Result<Option<NodePowerResult>, String> {
        state
            .lock()?
            .cached_node_power(stat, 0)
            .map_err(|err| err.to_string())
    };
    assert_eq!(cached(PowerStat::Life)?, None);

    let life = state.compute_node_power(PowerStat::Life, 0)?;
    assert_eq!(cached(PowerStat::Life)?, Some(life.clone()));
    assert_eq!(state.compute_node_power(PowerStat::Life, 0)?, life);
    let es = cached(PowerStat::Es)?.ok_or("energy shield is not cached")?;
    assert_eq!(state.compute_node_power(PowerStat::Es, 0)?, es);

    state.toggle_passive_node(2, 0)?;
    assert_eq!(cached(PowerStat::Life)?, None);
    let after = state.compute_node_power(PowerStat::Life, 0)?;
    assert_ne!(after, life, "the allocated node is no candidate");
    assert_eq!(cached(PowerStat::Life)?, Some(after));
    Ok(())
}

#[test]
fn rank_anoints_ranks_unallocated_notables_and_caches_results() -> TestResult {
    let state = loaded_state()?;
    state.toggle_passive_node(2, 0)?;

    let cached = |stat, query| -> Result<Option<AnointRankResult>, String> {
        state
            .lock()?
            .cached_anoint_ranking(stat, query)
            .map_err(|err| err.to_string())
    };
    assert_eq!(cached(PowerStat::Life, None)?, None);

    let life = state.rank_anoints(PowerStat::Life, None)?;
    assert_eq!(life.stat, PowerStat::Life);
    assert_eq!(life.entries.len(), 1);
    assert_eq!(life.entries[0].node_id, 2);
    assert_eq!(life.entries[0].name, "Brute");
    assert!(life.entries[0].delta > 0.0);
    assert_eq!(cached(PowerStat::Life, None)?, Some(life));

    let filtered = state.rank_anoints(PowerStat::Life, Some("brute"))?;
    assert_eq!(filtered.entries.len(), 1);
    let empty = state.rank_anoints(PowerStat::Life, Some("missing"))?;
    assert_eq!(empty.entries, [] as [pob_app::AnointRankEntry; 0]);

    state.toggle_passive_node(2, 0)?;
    assert_eq!(cached(PowerStat::Life, None)?, None);
    assert_eq!(
        state.rank_anoints(PowerStat::Life, None)?.entries,
        [] as [pob_app::AnointRankEntry; 0]
    );
    Ok(())
}

#[test]
fn export_and_import_tree_url_round_trip_active_spec() -> TestResult {
    let state = loaded_state()?;
    let url = state.export_active_tree_url()?;
    assert!(url.contains("pathofexile.com/passive-skill-tree/"), "{url}");

    state.toggle_passive_node(2, 0)?;
    assert_eq!(
        state.build_view()?.ok_or("missing build")?.allocated_nodes,
        vec![1]
    );

    let restored = state.import_tree_url(&url)?;
    assert_eq!(restored.allocated_nodes, vec![1, 2]);
    assert!(restored.evaluated);

    assert!(state.import_tree_url("not a url").is_err());
    assert_eq!(
        state.build_view()?.ok_or("missing build")?.allocated_nodes,
        vec![1, 2]
    );
    Ok(())
}

#[test]
fn compare_tree_specs_reports_node_differences_and_validates_indices() -> TestResult {
    let state = loaded_state()?;
    state.duplicate_set(SetKind::TreeSpec, 1, Some("Second".to_owned()), true)?;
    state.toggle_passive_node(3, 0)?;

    let diff = state.compare_tree_specs(1, 2)?;
    assert_eq!(diff.added_nodes, vec![3]);
    assert_eq!(diff.removed_nodes, [] as [u32; 0]);
    assert_eq!(diff.shared_node_count, 2);

    let reverse = state.compare_tree_specs(2, 1)?;
    assert_eq!(reverse.added_nodes, [] as [u32; 0]);
    assert_eq!(reverse.removed_nodes, vec![3]);
    assert_eq!(reverse.shared_node_count, 2);

    assert!(state.compare_tree_specs(1, 9).is_err());
    Ok(())
}
