//! Tests for desktop passive tree viewport, toggle, weapon-set, refund preview, anoint ranking,
//! tree URL, and spec compare commands.

use pob_build::{
    AnointRankResult, BuildError, CancelToken, NodePowerRequest, NodePowerResult, PowerMetric,
    PowerStat, SetKind,
};
use pob_core::Game;

use crate::edit::tree_choices::{TreeChoice, TreeChoicePreview};
use crate::tests::{loaded_state, test_data_internal, test_state};

type TestResult = Result<(), Box<dyn std::error::Error>>;

const fn mastery(node_id: u32, effect_id: u32) -> TreeChoicePreview {
    TreeChoicePreview::Mastery { node_id, effect_id }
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
            .is_err_and(|e| e.to_string().contains("start"))
    );
    assert!(
        state
            .toggle_passive_node(99, 0)
            .is_err_and(|e| e.to_string().contains("99"))
    );
    assert!(state.toggle_passive_node(2, 1).is_err());
    Ok(())
}

#[test]
fn preview_mastery_effect_reports_deltas_without_changing_the_build() -> TestResult {
    let state = test_state();
    state.lock()?.load_game_data(mastery_test_data()?);
    state.import_build(
        "<PathOfBuilding><Build level=\"30\" className=\"Marauder\"/><Tree activeSpec=\"1\">\
         <Spec treeVersion=\"3_30\" classId=\"1\" nodes=\"1,2,4\" masteryEffects=\"{4,102}\"/></Tree></PathOfBuilding>",
    )?;
    let before = state.build_view()?.ok_or("missing build view")?;

    let preview = state.preview_tree_choice(&mastery(4, 101))?;
    assert_eq!((preview.node_id, preview.allocated), (4, true));
    let life = preview
        .deltas
        .iter()
        .find(|delta| delta.stat == "Life")
        .ok_or("missing Life delta")?;
    // The swap adds +50 Life and removes +30 Strength (+15 Life).
    assert!((life.delta - 35.0).abs() < 1e-6, "{life:?}");

    let after = state.build_view()?.ok_or("missing build view")?;
    assert_eq!(after.mastery_effects.get(&4), Some(&102));
    assert_eq!(after.stats, before.stats);
    assert!(!after.session.can_undo);

    assert!(
        state
            .preview_tree_choice(&mastery(99, 101))
            .is_err_and(|e| e.to_string().contains("99"))
    );
    assert!(
        state
            .preview_tree_choice(&mastery(2, 101))
            .is_err_and(|e| e.to_string().contains("mastery"))
    );
    assert!(
        state
            .preview_tree_choice(&mastery(4, 999))
            .is_err_and(|e| e.to_string().contains("999"))
    );
    Ok(())
}

#[test]
fn desktop_poe2_weapon_set_allocation_updates_view() -> TestResult {
    let state = test_state();
    state.import_build(
        "<PathOfBuilding2><Build level=\"12\" className=\"Marauder\" mainSocketGroup=\"1\"/>\
         <Tree activeSpec=\"1\"><Spec treeVersion=\"1_0\" classId=\"1\" nodes=\"1\"/></Tree></PathOfBuilding2>",
    )?;
    state
        .lock()?
        .load_game_data(test_data_internal(Game::Poe2)?);

    let after = state.allocate_passive_nodes(&[2, 3], 1)?;
    assert_eq!(after.allocated_nodes, vec![1, 2, 3]);
    assert_eq!(after.weapon_set_nodes, [vec![2, 3], vec![], vec![]]);

    let promoted = state.allocate_passive_nodes(&[2, 3], 0)?;
    assert_eq!(
        promoted.weapon_set_nodes,
        [Vec::<u32>::new(), vec![], vec![]]
    );
    Ok(())
}

fn life_request() -> NodePowerRequest {
    NodePowerRequest {
        metric: PowerMetric::Stat("Life".to_owned()),
        max_depth: None,
        weapon_set: 0,
    }
}

#[test]
fn node_power_matches_the_node_preview_without_changing_the_build() -> TestResult {
    let state = loaded_state()?;
    state.toggle_passive_node(2, 0)?;
    let before = state.build_view()?;

    let power = state.compute_node_power(&life_request(), &CancelToken::new())?;

    let ids: Vec<u32> = power.entries.iter().map(|entry| entry.node_id).collect();
    assert_eq!(ids, vec![2]);
    let preview = state.preview_nodes_allocation(&[2], 0)?;
    let expected = preview
        .deltas
        .iter()
        .find(|delta| delta.stat == "Life")
        .map_or(0.0, |delta| delta.delta);
    assert!((power.entries[0].power - expected).abs() < 1e-9);
    assert_eq!(power.entries[0].points, Some(1));
    assert_eq!(state.build_view()?, before);
    let set1 = NodePowerRequest {
        weapon_set: 1,
        ..life_request()
    };
    assert!(
        state
            .compute_node_power(&set1, &CancelToken::new())
            .is_err()
    );
    Ok(())
}

#[test]
fn node_power_is_cached_until_the_build_changes() -> TestResult {
    let state = loaded_state()?;
    let request = life_request();
    let cached = || -> Result<Option<NodePowerResult>, crate::SessionError> {
        state
            .lock()?
            .cached_node_power(&request)
            .map_err(crate::SessionError::from)
    };
    assert_eq!(cached()?, None);

    let life = state.compute_node_power(&request, &CancelToken::new())?;
    assert_eq!(cached()?, Some(life.clone()));
    assert_eq!(
        state.compute_node_power(&request, &CancelToken::new())?,
        life
    );

    state.toggle_passive_node(2, 0)?;
    assert_eq!(cached()?, None);
    let after = state.compute_node_power(&request, &CancelToken::new())?;
    assert_ne!(after, life, "the node is no longer allocated");
    assert_eq!(cached()?, Some(after));
    Ok(())
}

#[test]
fn canceled_node_power_stops_without_caching() -> TestResult {
    let state = loaded_state()?;
    let cancel = CancelToken::new();
    cancel.cancel();
    let result = state.compute_node_power(&life_request(), &cancel);
    assert!(
        matches!(
            result,
            Err(crate::SessionError::Build(BuildError::Canceled))
        ),
        "{result:?}"
    );
    assert_eq!(state.lock()?.cached_node_power(&life_request())?, None);
    Ok(())
}

#[test]
fn rank_anoints_ranks_unallocated_notables_and_caches_results() -> TestResult {
    let state = loaded_state()?;
    state.toggle_passive_node(2, 0)?;

    let cached = |stat, query| -> Result<Option<AnointRankResult>, crate::SessionError> {
        state
            .lock()?
            .cached_anoint_ranking(stat, 0, query)
            .map_err(crate::SessionError::from)
    };
    assert_eq!(cached(PowerStat::Life, None)?, None);

    let life = state.rank_anoints(PowerStat::Life, 0, None, &CancelToken::new())?;
    assert_eq!(life.stat, PowerStat::Life);
    assert_eq!(life.entries.len(), 1);
    assert_eq!(life.entries[0].node_id, 2);
    assert_eq!(life.entries[0].name, "Brute");
    assert!(life.entries[0].delta > 0.0);
    assert_eq!(cached(PowerStat::Life, None)?, Some(life));

    let filtered = state.rank_anoints(PowerStat::Life, 0, Some("brute"), &CancelToken::new())?;
    assert_eq!(filtered.entries.len(), 1);
    let empty = state.rank_anoints(PowerStat::Life, 0, Some("missing"), &CancelToken::new())?;
    assert_eq!(empty.entries, [] as [pob_build::AnointRankEntry; 0]);

    state.toggle_passive_node(2, 0)?;
    assert_eq!(cached(PowerStat::Life, None)?, None);
    assert_eq!(
        state
            .rank_anoints(PowerStat::Life, 0, None, &CancelToken::new())?
            .entries,
        [] as [pob_build::AnointRankEntry; 0]
    );
    Ok(())
}

#[test]
fn canceled_anoint_ranking_returns_no_results_and_does_not_fill_the_cache() -> TestResult {
    let state = loaded_state()?;
    state.toggle_passive_node(2, 0)?;
    let cancel = CancelToken::new();
    cancel.cancel();
    assert!(matches!(
        state.rank_anoints(PowerStat::Life, 0, None, &cancel),
        Err(crate::SessionError::Build(BuildError::Canceled))
    ));
    assert_eq!(
        state
            .lock()?
            .cached_anoint_ranking(PowerStat::Life, 0, None)?,
        None
    );
    state.rank_anoints(PowerStat::Life, 0, None, &CancelToken::new())?;
    assert!(matches!(
        state.rank_anoints(PowerStat::Life, 0, None, &cancel),
        Err(crate::SessionError::Build(BuildError::Canceled))
    ));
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

    let restored = state.import_tree_url(&url, "Plan".to_owned())?;
    assert_eq!(restored.allocated_nodes, vec![1, 2]);
    assert!(restored.evaluated);

    assert!(
        state
            .import_tree_url("not a url", "Plan".to_owned())
            .is_err()
    );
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

#[test]
fn desktop_reset_tree_keeps_the_class_start_and_undoes() -> TestResult {
    let state = loaded_state()?;
    let before = state.build_view()?.ok_or("missing build view")?;
    let counts = before.allocation_counts.as_ref().ok_or("no counts")?;
    assert_eq!(counts.points, 1);
    // 99 level points, 23 quest points, and 1 `ExtraPoints` for killing all bandits.
    assert_eq!(counts.max_points, 123);

    let view = state.reset_tree()?;
    let counts = view.allocation_counts.ok_or("no counts")?;
    assert_eq!(counts.points, 0);
    assert_eq!(counts.total, 1, "the class start node stays");
    assert_eq!(counts.max_ascendancy, 8);

    let view = state.undo_build()?;
    assert_eq!(view.allocation_counts, before.allocation_counts);

    assert!(test_state().reset_tree().is_err());
    Ok(())
}

#[test]
fn preview_node_toggle_keeps_the_active_allocation() -> TestResult {
    let state = loaded_state()?;
    let preview = state.preview_node_toggle(3, 0)?;
    assert!(preview.allocated);
    assert_eq!(
        state.build_view()?.ok_or("missing view")?.allocated_nodes,
        vec![1, 2]
    );

    Ok(())
}

#[test]
fn desktop_allocates_and_previews_node_paths() -> TestResult {
    let state = loaded_state()?;
    state.toggle_passive_node(2, 0)?;
    let preview = state.preview_nodes_allocation(&[2, 3], 0)?;
    assert!(preview.allocated);
    assert_eq!(preview.node_id, 3);
    assert!(preview.deltas.iter().any(|delta| delta.stat == "Str"));
    assert_eq!(
        state.build_view()?.ok_or("missing view")?.allocated_nodes,
        vec![1]
    );

    let view = state.allocate_passive_nodes(&[2, 3], 0)?;
    assert_eq!(view.allocated_nodes, vec![1, 2, 3]);
    assert!(state.allocate_passive_nodes(&[2, 99], 0).is_err());
    assert!(state.preview_nodes_allocation(&[], 0).is_err());
    let after = state.build_view()?.ok_or("missing view")?;
    assert_eq!(after.allocated_nodes, vec![1, 2, 3]);
    Ok(())
}

#[test]
fn desktop_mastery_effect_and_cluster_counts_update_view_and_undo() -> TestResult {
    let state = loaded_state()?;
    state.lock()?.load_game_data(mastery_test_data()?);

    state.import_build(
        "<PathOfBuilding><Build level=\"30\" className=\"Marauder\"/>\
        <Tree activeSpec=\"1\"><Spec treeVersion=\"3_30\" classId=\"1\" nodes=\"1,2,4,65536\"/></Tree></PathOfBuilding>",
    )?;
    let cluster_view = state.build_view()?.ok_or("missing cluster view")?;
    let counts = cluster_view.allocation_counts.ok_or("no counts")?;
    assert_eq!((counts.points, counts.total), (3, 4));
    let cluster_life = cluster_view
        .stats
        .get("Life")
        .copied()
        .ok_or("missing cluster Life")?;

    let with_effect = state.make_tree_choice(&TreeChoice::Mastery {
        node_id: 4,
        effect_id: Some(101),
    })?;
    assert_eq!(with_effect.mastery_effects.get(&4), Some(&101));
    let life_after = with_effect
        .stats
        .get("Life")
        .copied()
        .ok_or("missing Life")?;
    assert!((life_after - cluster_life - 50.0).abs() < 1e-6);

    let undone = state.undo_build()?;
    assert!(undone.mastery_effects.is_empty());
    let redone = state.redo_build()?;
    assert_eq!(redone.mastery_effects.get(&4), Some(&101));
    Ok(())
}

/// `PoE 1` test game data with mastery node 4 (linked to node 2) that offers effects 101
/// (`+50 to maximum Life`) and 102 (`+30 to Strength`).
fn mastery_test_data() -> Result<pob_build::GameData, Box<dyn std::error::Error>> {
    let mut game_data = test_data_internal(Game::Poe1)?;
    let mastery_tree = pob_fixtures::desktop_mastery_tree()?;
    game_data
        .trees
        .insert(mastery_tree.tree_version.clone(), mastery_tree.clone());
    game_data.tree = mastery_tree;
    Ok(game_data)
}
