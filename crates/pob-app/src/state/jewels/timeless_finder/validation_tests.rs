//! Validation and error-path tests for the timeless jewel seed finder.

use pob_core::Game;
use serde_json::json;

use super::tests::{BUILD, TestResult, filter, finder_state, request};
use super::*;
use crate::tests::bundle_with_tree;

#[test]
fn finder_requests_require_fields() -> TestResult {
    let search = serde_json::to_value(request(vec![filter("karui_notable_strength", 0.0)], false))?;
    for field in ["conqueror", "allocated_only"] {
        let mut missing = search.clone();
        missing
            .as_object_mut()
            .ok_or("not an object")?
            .remove(field);
        assert!(
            serde_json::from_value::<TimelessSeedSearchRequest>(missing).is_err(),
            "{field}"
        );
    }
    for field in ["weight", "min_weight"] {
        let mut missing = search.clone();
        missing["filters"][0]
            .as_object_mut()
            .ok_or("not an object")?
            .remove(field);
        assert!(
            serde_json::from_value::<TimelessSeedSearchRequest>(missing).is_err(),
            "{field}"
        );
    }
    let apply = json!({"jewel_type": 2, "socket_node_id": 10, "seed": 10000, "conqueror": "Kaom"});
    assert!(serde_json::from_value::<ApplyTimelessSeedRequest>(apply).is_err());
    Ok(())
}

#[test]
fn search_rejects_invalid_requests_and_missing_tables() -> TestResult {
    let state = finder_state("invalid")?;
    let invalid = |change: &dyn Fn(&mut TimelessSeedSearchRequest)| {
        let mut request = request(vec![filter("karui_notable_strength", 0.0)], false);
        change(&mut request);
        matches!(
            state.timeless_search_snapshot(&request),
            Err(AppError::InvalidInput(_))
        )
    };
    assert!(invalid(&|r| r.filters.clear()));
    assert!(invalid(&|r| r.filters[0].weight = f64::NAN));
    assert!(invalid(&|r| r.filters[0].second_weight = f64::NEG_INFINITY));
    assert!(invalid(
        &|r| r.filters[0].mod_id = "vaal_small_life".to_owned()
    ));
    assert!(invalid(&|r| r
        .filters
        .push(filter("karui_notable_strength", 1.0))));
    assert!(invalid(&|r| r.socket_node_id = 15));
    assert!(invalid(&|r| r.socket_node_id = 29712));
    assert!(invalid(&|r| r.socket_node_id = 99));
    assert!(invalid(&|r| r.conqueror = "Doryani".to_owned()));
    assert!(invalid(&|r| r.jewel_type = 0));
    let mut brutal = request(vec![filter("maraketh_notable_dexterity", 0.0)], false);
    brutal.jewel_type = 3;
    brutal.conqueror = "Asenath".to_owned();
    let missing = state.find_timeless_seeds(&brutal);
    assert!(
        matches!(missing, Err(AppError::Bundle(message)) if message.contains("BrutalRestraint.zip"))
    );
    Ok(())
}

#[test]
fn apply_rejects_invalid_seeds_and_skips_unallocated_sockets() -> TestResult {
    let mut state = finder_state("apply-invalid")?;
    let apply = |jewel_type, socket_node_id, seed, conqueror: &str| ApplyTimelessSeedRequest {
        jewel_type,
        socket_node_id,
        seed,
        conqueror: conqueror.to_owned(),
        socket_jewel: true,
        devotion_variants: [1, 1],
    };
    assert!(
        state
            .apply_timeless_seed(&apply(2, 10, 9999, "Kaom"))
            .is_err()
    );
    assert!(
        state
            .apply_timeless_seed(&apply(2, 10, 10000, "Xibaqua"))
            .is_err()
    );
    assert!(
        state
            .apply_timeless_seed(&apply(2, 29712, 10000, "Kaom"))
            .is_err()
    );
    assert!(
        state
            .apply_timeless_seed(&apply(2, 99, 10000, "Kaom"))
            .is_err()
    );
    // Elegant Hubris uses a seed step of 20; off-step seeds are rejected without an undo step.
    assert!(
        state
            .apply_timeless_seed(&apply(5, 10, 2005, "Cadiro"))
            .is_err()
    );
    assert!(!state.can_undo());
    // On-step Elegant Hubris seed succeeds and uppercase conqueror input is normalized.
    let hubris = state.apply_timeless_seed(&apply(5, 10, 2020, "CADIRO"))?;
    assert!(hubris.socketed);
    assert!(
        state.active_build_ref()?.items[0]
            .text
            .contains("Commissioned 2020 coins to commemorate Cadiro")
    );
    state.undo()?;
    state.import_build(&BUILD.replace("nodes=\"1,10,15\"", "nodes=\"1,15\""))?;
    let applied = state.apply_timeless_seed(&apply(2, 10, 10000, "KAOM"))?;
    assert!(!applied.socketed);
    let doc = state.active_build_ref()?;
    assert_eq!(doc.items.len(), 1);
    assert!(
        doc.items[0]
            .text
            .contains("Commanded leadership over 10000 warriors under Kaom")
    );
    assert!(active_spec(doc).is_some_and(|spec| spec.sockets.is_empty()));
    Ok(())
}

#[test]
fn without_socket_jewel_the_jewel_only_goes_into_the_item_list() -> TestResult {
    // Upstream sockets a found jewel only with `Socket Jewel` (`socketAllocate`).
    let mut state = finder_state("apply-no-socket")?;
    let applied = state.apply_timeless_seed(&ApplyTimelessSeedRequest {
        jewel_type: 2,
        socket_node_id: 10,
        seed: 10000,
        conqueror: "Kaom".to_owned(),
        socket_jewel: false,
        devotion_variants: [1, 1],
    })?;
    assert!(!applied.socketed);
    let doc = state.active_build_ref()?;
    assert_eq!(doc.items.len(), 1);
    assert!(active_spec(doc).is_some_and(|spec| spec.sockets.is_empty()));
    Ok(())
}

#[test]
fn a_minimum_weight_must_be_finite_and_at_least_zero() -> TestResult {
    let state = finder_state("min-weight")?;
    for min_weight in [-1.0, f64::NAN, f64::INFINITY] {
        let search = request(vec![filter("karui_notable_strength", min_weight)], false);
        assert!(state.find_timeless_seeds(&search).is_err(), "{min_weight}");
    }
    Ok(())
}

#[test]
fn rejects_poe2_builds_across_catalog_search_and_apply() -> TestResult {
    let mut state = AppState::new();
    let bundle = bundle_with_tree(
        Game::Poe2,
        json!({
            "game": "poe2", "tree_version": "0_5", "upstream_commit": "test",
            "classes": [{"id": 7, "name": "Sorceress", "base_str": 7, "base_dex": 7,
                         "base_int": 15, "start_node": 1, "ascendancies": []}],
            "mastery_effects": {},
            "groups": [{"id": 1, "x": 0.0, "y": 0.0, "orbits": [0], "nodes": [1]}],
            "nodes": [{"mastery_effect_ids": [], "unlock_nodes": [], "free_allocate": false, "id": 1, "name": "Start", "kind": "class_start", "ascendancy_name": null,
                       "class_start_index": null, "group_id": 1, "orbit": 0, "orbit_index": 0,
                       "out_edges": [], "in_edges": [], "stats": [], "grant_passive_points": 0}],
        }),
    )?;
    state.load_bundle(bundle);
    state.import_build(
        "<PathOfBuilding2><Build level=\"50\" className=\"Sorceress\"/>\
         <Tree activeSpec=\"1\"><Spec classId=\"7\" treeVersion=\"0_5\" nodes=\"1\"/></Tree>\
         <Items activeItemSet=\"1\"><ItemSet id=\"1\"/></Items>\
         <Config activeConfigSet=\"1\"><ConfigSet id=\"1\"/></Config></PathOfBuilding2>",
    )?;
    assert!(matches!(
        state.timeless_finder_catalog(2),
        Err(AppError::InvalidInput(_))
    ));
    assert!(matches!(
        state
            .timeless_search_snapshot(&request(vec![filter("karui_notable_strength", 0.0)], false)),
        Err(AppError::InvalidInput(_))
    ));
    assert!(matches!(
        state.apply_timeless_seed(&ApplyTimelessSeedRequest {
            jewel_type: 2,
            socket_node_id: 10,
            seed: 10000,
            conqueror: "Kaom".to_owned(),
            socket_jewel: false,
            devotion_variants: [1, 1],
        }),
        Err(AppError::InvalidInput(_))
    ));
    Ok(())
}
