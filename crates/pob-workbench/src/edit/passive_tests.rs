//! Tests for desktop passive tree viewport, toggle, weapon-set, refund preview, anoint ranking,
//! tree URL, and spec compare commands.

use std::fs;
use std::path::PathBuf;

use pob_app::{
    AnointRankResult, ApplyTimelessSeedRequest, NodePowerRequest, NodePowerResult, PowerStat,
    SetKind, TimelessFallbackWeightsRequest, TimelessModFilter, TimelessSeedSearchRequest,
};
use pob_core::Game;
use pob_data_gen::game_data::{
    LegionData, LegionNodeDef, TimelessIndex, TimelessLuts, TimelessNodeIndex,
};

use super::tree_choices::{TreeChoice, TreeChoicePreview};
use crate::Workbench;
use crate::tests::{loaded_state, test_bundle_internal, test_state};
use crate::views::tree_annotations_tests::positioned_bundle;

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
    state.lock()?.load_bundle(mastery_test_bundle()?);
    state.import_build(
        "<PathOfBuilding><Build level=\"30\" className=\"Marauder\"/><Tree activeSpec=\"1\">\
         <Spec classId=\"1\" nodes=\"1,2,4\" masteryEffects=\"{4,102}\"/></Tree></PathOfBuilding>",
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
         <Tree activeSpec=\"1\"><Spec classId=\"1\" nodes=\"1\"/></Tree></PathOfBuilding2>",
    )?;
    state.lock()?.load_bundle(test_bundle_internal(Game::Poe2)?);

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

/// The node power request of the life stat, as the UI sends it.
const LIFE_REQUEST: &str =
    r#"{"metric":{"kind":"stat","stat":"Life"},"max_depth":null,"weapon_set":0}"#;

#[test]
fn node_power_matches_the_node_preview_without_changing_the_build() -> TestResult {
    let state = loaded_state()?;
    state.toggle_passive_node(2, 0)?;
    let before = state.build_view()?;

    let power = state.compute_node_power(&serde_json::from_str(LIFE_REQUEST)?)?;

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
        ..serde_json::from_str(LIFE_REQUEST)?
    };
    assert!(state.compute_node_power(&set1).is_err());
    Ok(())
}

#[test]
fn node_power_is_cached_until_the_build_changes() -> TestResult {
    let state = loaded_state()?;
    let request: NodePowerRequest = serde_json::from_str(LIFE_REQUEST)?;
    let cached = || -> Result<Option<NodePowerResult>, crate::WorkbenchError> {
        state
            .lock()?
            .cached_node_power(&request)
            .map_err(crate::WorkbenchError::from)
    };
    assert_eq!(cached()?, None);

    let life = state.compute_node_power(&request)?;
    assert_eq!(cached()?, Some(life.clone()));
    assert_eq!(state.compute_node_power(&request)?, life);

    state.toggle_passive_node(2, 0)?;
    assert_eq!(cached()?, None);
    let after = state.compute_node_power(&request)?;
    assert_ne!(after, life, "the node is no longer allocated");
    assert_eq!(cached()?, Some(after));
    Ok(())
}

#[test]
fn rank_anoints_ranks_unallocated_notables_and_caches_results() -> TestResult {
    let state = loaded_state()?;
    state.toggle_passive_node(2, 0)?;

    let cached = |stat, query| -> Result<Option<AnointRankResult>, crate::WorkbenchError> {
        state
            .lock()?
            .cached_anoint_ranking(stat, 0, query)
            .map_err(crate::WorkbenchError::from)
    };
    assert_eq!(cached(PowerStat::Life, None)?, None);

    let life = state.rank_anoints(PowerStat::Life, 0, None)?;
    assert_eq!(life.stat, PowerStat::Life);
    assert_eq!(life.entries.len(), 1);
    assert_eq!(life.entries[0].node_id, 2);
    assert_eq!(life.entries[0].name, "Brute");
    assert!(life.entries[0].delta > 0.0);
    assert_eq!(cached(PowerStat::Life, None)?, Some(life));

    let filtered = state.rank_anoints(PowerStat::Life, 0, Some("brute"))?;
    assert_eq!(filtered.entries.len(), 1);
    let empty = state.rank_anoints(PowerStat::Life, 0, Some("missing"))?;
    assert_eq!(empty.entries, [] as [pob_app::AnointRankEntry; 0]);

    state.toggle_passive_node(2, 0)?;
    assert_eq!(cached(PowerStat::Life, None)?, None);
    assert_eq!(
        state.rank_anoints(PowerStat::Life, 0, None)?.entries,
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

const DOUBLE_DAMAGE: &str = "karui_notable_double_damage";
const LETHAL_PRIDE_TABLE_SIZE: usize = 8001;

struct TimelessTableDir(PathBuf);

impl Drop for TimelessTableDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn timeless_desktop(
    name: &str,
) -> Result<(Workbench, TimelessTableDir), Box<dyn std::error::Error>> {
    let mut bundle = positioned_bundle()?;
    bundle.data.legion = LegionData {
        nodes: vec![LegionNodeDef {
            id: DOUBLE_DAMAGE.to_owned(),
            name: "Double Damage".to_owned(),
            stat_lines: vec!["5% chance to deal Double Damage".to_owned()],
            sorted_stats: Vec::new(),
            stats: Vec::new(),
        }],
        ..LegionData::default()
    };
    bundle.data.timeless_index = TimelessIndex {
        size: 1,
        size_notable: 1,
        nodes: vec![TimelessNodeIndex {
            id: 2,
            index: 0,
            size: 1,
        }],
        local_to_global: vec![vec![], vec![[0, 337]]],
    };
    let dir = TimelessTableDir(std::env::temp_dir().join(format!(
        "pobrs-desktop-timeless-{}-{name}",
        std::process::id()
    )));
    fs::create_dir_all(&dir.0)?;
    let mut table = vec![1_u8; LETHAL_PRIDE_TABLE_SIZE];
    table[500] = 0;
    pob_fixtures::write_timeless_table(&dir.0.join("LethalPride.zip"), &table)?;
    bundle.data.timeless = TimelessLuts::new(dir.0.clone());
    let desktop = test_state();
    desktop.import_build(
        "<PathOfBuilding><Build level=\"90\" className=\"Marauder\"/>\
         <Tree activeSpec=\"1\"><Spec classId=\"1\" nodes=\"1,2,5\"/>\
         </Tree></PathOfBuilding>",
    )?;
    desktop.lock()?.load_bundle(bundle);
    Ok((desktop, dir))
}

fn timeless_request() -> TimelessSeedSearchRequest {
    TimelessSeedSearchRequest {
        allocated_only: true,
        node_distance: 0,
        protected_nodes: Vec::new(),
        total_minimum_weight: None,
        fallback_filters: Vec::new(),
        unweighted_desired_ids: Vec::new(),
        conqueror: "Kaom".to_owned(),
        filters: vec![TimelessModFilter {
            mod_id: DOUBLE_DAMAGE.to_owned(),
            weight: 2.0,
            second_weight: 1.0,
            min_weight: 0.0,
        }],
        jewel_type: 2,
        socket_node_id: 5,
    }
}

fn timeless_apply() -> ApplyTimelessSeedRequest {
    ApplyTimelessSeedRequest {
        conqueror: "Kaom".to_owned(),
        jewel_type: 2,
        socket_jewel: true,
        devotion_variants: [1, 1],
        seed: 10_500,
        socket_node_id: 5,
    }
}

#[test]
fn desktop_timeless_catalog_and_off_lock_search() -> TestResult {
    let (desktop, _dir) = timeless_desktop("catalog-search")?;
    let catalog = desktop.timeless_finder_catalog(2)?;
    assert_eq!(catalog.jewel_types.len(), 11);
    assert_eq!(catalog.jewel_types[1].name, "Lethal Pride");
    assert!(catalog.jewel_types[1].conquerors[0].lut_available);
    assert!(catalog.sockets[0].allocated);
    let ids: Vec<_> = catalog
        .searchable_mods
        .iter()
        .map(|m| m.id.as_str())
        .collect();
    assert_eq!(ids[..2], ["total_strength", DOUBLE_DAMAGE]);

    let request = timeless_request();
    let snapshot = desktop.timeless_search_snapshot(&request)?;
    let result = {
        let session = desktop.lock()?;
        assert!(session.active_build().is_some());
        snapshot.run()?
    };
    assert_eq!(desktop.find_timeless_seeds(&request)?, result);
    assert_eq!(result.seeds_scanned, LETHAL_PRIDE_TABLE_SIZE);
    let [found] = result.results.as_slice() else {
        return Err(format!("expected one matching seed, got {result:?}").into());
    };
    assert_eq!((found.seed, found.matched_count), (10_500, 1));
    assert!((found.total_score - 2.0).abs() < f64::EPSILON);
    assert_eq!(found.matches[0].original_name, "Brute");

    let view = desktop.apply_timeless_seed(&timeless_apply())?;
    assert!(view.session.can_undo && view.session.is_dirty);
    let [item] = view.all_items.as_slice() else {
        return Err("expected one timeless jewel in the item pool".into());
    };
    assert!(
        item.raw
            .contains("Commanded leadership over 10500 warriors under Kaom")
    );
    assert_eq!(view.jewel_sockets[0].item_id, Some(item.id));
    let [node] = view.tree_annotations.timeless_nodes.as_slice() else {
        return Err("expected one conquered passive".into());
    };
    assert_eq!(node.node_id, 2);
    assert_eq!(node.stats, found.matches[0].stat_lines);
    let undone = desktop.undo_build()?;
    assert_eq!(undone.all_items, []);
    assert_eq!(undone.tree_annotations.timeless_nodes, []);
    assert!(!undone.session.can_undo);

    // The fallback weights run outside the lock. An unknown jewel type has none.
    let request = |jewel_type| TimelessFallbackWeightsRequest {
        jewel_type,
        stat: "Life".to_owned(),
    };
    assert!(desktop.timeless_fallback_weights(&request(2)).is_ok());
    assert!(desktop.timeless_fallback_weights(&request(12)).is_err());
    Ok(())
}

#[test]
fn desktop_timeless_rejects_invalid_requests_and_poe2_builds() -> TestResult {
    let desktop = loaded_state()?;
    assert!(
        desktop
            .timeless_finder_catalog(12)
            .is_err_and(|err| err.to_string().contains("1 to 11"))
    );
    let mut request = timeless_request();
    request.socket_node_id = 2;
    assert!(
        desktop
            .find_timeless_seeds(&request)
            .is_err_and(|err| err.to_string().contains("not a base-tree jewel socket"))
    );
    let mut apply = timeless_apply();
    apply.seed = 9999;
    assert!(
        desktop
            .apply_timeless_seed(&apply)
            .is_err_and(|err| err.to_string().contains("seeds are"))
    );
    assert!(
        !desktop
            .build_view()?
            .ok_or("missing view")?
            .session
            .can_undo
    );

    desktop.import_build(
        "<PathOfBuilding2><Build level=\"90\" className=\"Sorceress\"/></PathOfBuilding2>",
    )?;
    for rejected in [
        desktop.timeless_finder_catalog(2).map(|_| ()),
        desktop.find_timeless_seeds(&timeless_request()).map(|_| ()),
        desktop.apply_timeless_seed(&timeless_apply()).map(|_| ()),
    ] {
        assert!(
            rejected.is_err_and(|err| err.to_string().contains("needs a Path of Exile 1 build"))
        );
    }
    Ok(())
}

#[test]
fn desktop_reset_tree_keeps_the_class_start_and_undoes() -> TestResult {
    let state = loaded_state()?;
    let before = state.build_view()?.ok_or("missing build view")?;
    assert_eq!(before.allocation_counts.points, 1);
    // 99 level points, 23 quest points, and 1 `ExtraPoints` for killing all bandits.
    assert_eq!(before.allocation_counts.max_points, 123);

    let view = state.reset_tree()?;
    assert_eq!(view.allocation_counts.points, 0);
    assert_eq!(
        view.allocation_counts.total, 1,
        "the class start node stays"
    );
    assert_eq!(view.allocation_counts.max_ascendancy, 8);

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
    state.lock()?.load_bundle(mastery_test_bundle()?);

    state.import_build(
        "<PathOfBuilding><Build level=\"30\" className=\"Marauder\"/>\
        <Tree activeSpec=\"1\"><Spec classId=\"1\" nodes=\"1,2,4,65536\"/></Tree></PathOfBuilding>",
    )?;
    let cluster_view = state.build_view()?.ok_or("missing cluster view")?;
    assert_eq!(cluster_view.allocation_counts.points, 3);
    assert_eq!(cluster_view.allocation_counts.total, 4);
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

/// `PoE 1` test bundle with mastery node 4 (linked to node 2) that offers effects 101
/// (`+50 to maximum Life`) and 102 (`+30 to Strength`).
fn mastery_test_bundle() -> Result<pob_app::GameBundle, Box<dyn std::error::Error>> {
    let mut bundle = test_bundle_internal(Game::Poe1)?;
    let mastery_tree = pob_fixtures::desktop_mastery_tree()?;
    bundle
        .trees
        .insert(mastery_tree.tree_version.clone(), mastery_tree.clone());
    bundle.tree = mastery_tree;
    Ok(bundle)
}
