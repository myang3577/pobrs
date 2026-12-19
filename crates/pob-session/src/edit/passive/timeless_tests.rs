//! Tests for the Timeless Jewel Finder commands: the catalog, the seed search outside the state
//! lock, its cancellation, and seed application.

use std::fs;
use std::path::PathBuf;

use pob_build::{
    ApplyTimelessSeedRequest, BuildError, CancelToken, TimelessFallbackWeightsRequest,
    TimelessModFilter, TimelessSeedSearchRequest,
};
use pob_data_gen::game_data::{
    LegionData, LegionNodeDef, TimelessIndex, TimelessLuts, TimelessNodeIndex,
};

use crate::BuildSession;
use crate::tests::{loaded_state, test_state};
use crate::views::tree::annotation_tests::positioned_data;

type TestResult = Result<(), Box<dyn std::error::Error>>;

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
) -> Result<(BuildSession, TimelessTableDir), Box<dyn std::error::Error>> {
    let mut game_data = positioned_data()?;
    game_data.data.legion = LegionData {
        nodes: vec![LegionNodeDef {
            id: DOUBLE_DAMAGE.to_owned(),
            name: "Double Damage".to_owned(),
            stat_lines: vec!["5% chance to deal Double Damage".to_owned()],
            sorted_stats: Vec::new(),
            stats: Vec::new(),
        }],
        ..LegionData::default()
    };
    game_data.data.timeless_index = TimelessIndex {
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
    game_data.data.timeless = TimelessLuts::new(dir.0.clone());
    let desktop = test_state();
    desktop.import_build(
        "<PathOfBuilding><Build level=\"90\" className=\"Marauder\"/>\
         <Tree activeSpec=\"1\"><Spec classId=\"1\" nodes=\"1,2,5\"/>\
         </Tree></PathOfBuilding>",
    )?;
    desktop.lock()?.load_game_data(game_data);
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
        snapshot.run(&CancelToken::new())?
    };
    assert_eq!(
        desktop.find_timeless_seeds(&request, &CancelToken::new())?,
        result
    );
    let cancel = CancelToken::new();
    cancel.cancel();
    assert!(matches!(
        desktop.find_timeless_seeds(&request, &cancel),
        Err(crate::SessionError::Build(BuildError::Canceled))
    ));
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
            .find_timeless_seeds(&request, &CancelToken::new())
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
        desktop
            .find_timeless_seeds(&timeless_request(), &CancelToken::new())
            .map(|_| ()),
        desktop.apply_timeless_seed(&timeless_apply()).map(|_| ()),
    ] {
        assert!(
            rejected.is_err_and(|err| err.to_string().contains("needs a Path of Exile 1 build"))
        );
    }
    Ok(())
}
