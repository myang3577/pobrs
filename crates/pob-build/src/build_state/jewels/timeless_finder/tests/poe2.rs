//! The finder on a `PoE` 2 build: the seeds come from the rolls of the client, without a table.

use pob_core::Game;
use pob_data_gen::game_data::{LegionData, LegionNodeDef, NotableConquest, PoolNotable};
use serde_json::{Value, json};

use super::super::*;
use super::{TestResult, filter};
use crate::build_state::passive::stat_value;
use crate::tests::data_with_tree;
use crate::{evaluate_build, passive_tree_annotations};

const SOCKET: u32 = 10;
const SINISTER_SOCKET: u32 = 11;
const ALLOCATED_NOTABLE: u32 = 15;
const OTHER_NOTABLE: u32 = 16;
const KEYSTONE: u32 = 20;
const UNDYING_HATE: u8 = 7;

fn legion() -> LegionData {
    let notable = |id: &str, line: &str| LegionNodeDef {
        id: id.to_owned(),
        name: format!("Legion {id}"),
        stat_lines: vec![line.to_owned()],
        sorted_stats: Vec::new(),
        stats: Vec::new(),
    };
    let pool = |ids: [&str; 2]| {
        ids.map(|id| PoolNotable {
            id: id.to_owned(),
            weight: 100,
        })
        .into()
    };
    LegionData {
        nodes: vec![
            notable("kalguur_notable1", "+10 to Strength"),
            notable("kalguur_notable2", "+20 to Dexterity"),
            notable("abyss_notable_1", "+100 to maximum Life"),
            notable("abyss_notable_2", "+20 to Dexterity"),
        ],
        conquest: NotableConquest {
            pools: [
                (6, pool(["kalguur_notable1", "kalguur_notable2"])),
                (UNDYING_HATE, pool(["abyss_notable_1", "abyss_notable_2"])),
            ]
            .into(),
            jewel_slots: vec![SINISTER_SOCKET, SOCKET],
            ..NotableConquest::default()
        },
        ..LegionData::default()
    }
}

/// A build with the allocated socket 10. Notables 15 and 16 and keystone 20 are in its radius,
/// and only notable 15 is allocated.
fn state() -> Result<BuildState, Box<dyn std::error::Error>> {
    state_with_tree("1_0")
}

fn state_with_tree(tree_version: &str) -> Result<BuildState, Box<dyn std::error::Error>> {
    let places = [
        (1, "Start", "class_start", -9000.0),
        (SOCKET, "Jewel Socket", "jewel_socket", 0.0),
        (
            SINISTER_SOCKET,
            "Sinister Jewel Socket",
            "jewel_socket",
            100.0,
        ),
        (ALLOCATED_NOTABLE, "Near Notable", "notable", 500.0),
        (OTHER_NOTABLE, "Far Notable", "notable", 1000.0),
        (KEYSTONE, "Test Keystone", "keystone", 1100.0),
    ];
    let nodes: Vec<Value> = places
        .iter()
        .map(|&(id, name, kind, _)| {
            let edges: &[u32] = match id {
                1 => &[SOCKET],
                SOCKET => &[ALLOCATED_NOTABLE],
                _ => &[],
            };
            json!({"mastery_effect_ids": [], "unlock_nodes": [], "free_allocate": false, "id": id,
                   "name": name, "kind": kind, "group_id": id, "orbit": 0, "orbit_index": 0,
                   "out_edges": edges, "in_edges": [], "stats": [], "grant_passive_points": 0})
        })
        .collect();
    let groups: Vec<Value> = places
        .iter()
        .map(|&(id, _, _, x)| json!({"id": id, "x": x, "y": 0.0, "orbits": [0], "nodes": [id]}))
        .collect();
    let mut game_data = data_with_tree(
        Game::Poe2,
        json!({
            "groups": groups, "nodes": nodes, "mastery_effects": {},
            "game": "poe2", "tree_version": tree_version, "upstream_commit": "test",
            "classes": [{"id": 1, "name": "Sorceress", "start_node": 1, "ascendancies": [],
                         "base_str": 7, "base_dex": 7, "base_int": 15}],
        }),
    )?;
    game_data.data.legion = legion();
    let mut state = BuildState::new();
    state.load_game_data(game_data);
    state.import_build(&format!(
        "<PathOfBuilding2><Build level=\"90\" className=\"Sorceress\"/>\
         <Tree activeSpec=\"1\"><Spec classId=\"1\" treeVersion=\"{tree_version}\" nodes=\"1,10,15\"/></Tree>\
         <Items activeItemSet=\"1\"><ItemSet id=\"1\"/></Items>\
         <Config activeConfigSet=\"1\"><ConfigSet id=\"1\"/></Config></PathOfBuilding2>"
    ))?;
    Ok(state)
}

fn request(filters: Vec<TimelessModFilter>) -> TimelessSeedSearchRequest {
    TimelessSeedSearchRequest {
        jewel_type: UNDYING_HATE,
        socket_node_id: SOCKET,
        conqueror: "Amanamu".to_owned(),
        filters,
        fallback_filters: Vec::new(),
        unweighted_desired_ids: Vec::new(),
        allocated_only: false,
        node_distance: 0,
        protected_nodes: Vec::new(),
        total_minimum_weight: None,
    }
}

#[test]
fn the_catalog_offers_the_jewels_sockets_and_notables_of_the_game() -> TestResult {
    let catalog = state()?.timeless_finder_catalog(UNDYING_HATE)?;
    let types: Vec<_> = catalog
        .jewel_types
        .iter()
        .map(|kind| (kind.id, kind.name.as_str(), kind.seed_min, kind.seed_max))
        .collect();
    assert_eq!(
        types,
        [
            (6, "Heroic Tragedy", 100, 8000),
            (7, "Undying Hate", 79, 30_977)
        ]
    );
    let conquerors: Vec<Vec<&str>> = catalog
        .jewel_types
        .iter()
        .map(|kind| kind.conquerors.iter().map(|c| c.name.as_str()).collect())
        .collect();
    assert_eq!(
        conquerors,
        [
            vec!["Vorana", "Medved", "Olroth"],
            vec!["Amanamu", "Kulemak", "Kurgal", "Tecrod", "Ulaman"]
        ]
    );
    assert!(
        catalog
            .jewel_types
            .iter()
            .flat_map(|kind| &kind.conquerors)
            .all(|conqueror| conqueror.searchable)
    );
    let sockets: Vec<_> = catalog
        .sockets
        .iter()
        .map(|socket| {
            (
                socket.label.as_str(),
                socket.notables_in_radius,
                socket.allocated_notables_in_radius,
            )
        })
        .collect();
    assert_eq!(sockets, [("Jewel Socket 10 (Test Keystone)", 2, 1)]);
    let mods: Vec<_> = catalog
        .searchable_mods
        .iter()
        .map(|found| found.id.as_str())
        .collect();
    assert_eq!(mods, ["abyss_notable_1", "abyss_notable_2"]);
    Ok(())
}

#[test]
fn the_jewel_of_a_found_seed_gives_the_matched_notables() -> TestResult {
    let mut state = state()?;
    let found = state.find_timeless_seeds(&request(vec![filter("abyss_notable_1", 2.0)]))?;
    assert_eq!(found.seeds_scanned, 30_977 - 79 + 1);
    // The two notables have the same spawn weight, so one seed of four gives the first one twice.
    assert!((7000..8500).contains(&found.total_matches), "{found:?}");
    let best = &found.results[0];
    let matched: Vec<_> = best
        .matches
        .iter()
        .map(|m| (m.node_id, m.allocated))
        .collect();
    assert_eq!(matched, [(ALLOCATED_NOTABLE, true), (OTHER_NOTABLE, false)]);

    let life = |state: &BuildState| -> Result<f64, Box<dyn std::error::Error>> {
        let doc = state.active_build().ok_or("missing build")?;
        let data = state.game_data(Game::Poe2).ok_or("missing game data")?;
        Ok(stat_value(&evaluate_build(doc, data)?, "Life"))
    };
    let before = life(&state)?;
    let applied = state.apply_timeless_seed(&ApplyTimelessSeedRequest {
        jewel_type: UNDYING_HATE,
        socket_node_id: SOCKET,
        seed: best.seed,
        conqueror: "Amanamu".to_owned(),
        socket_jewel: true,
        devotion_variants: [1, 1],
    })?;
    assert!(applied.socketed);
    // Only notable 15 is allocated.
    assert!((life(&state)? - before - 100.0).abs() < 1e-9);
    let doc = state.active_build().ok_or("missing build")?;
    let data = state.game_data(Game::Poe2).ok_or("missing game data")?;
    let conquered: Vec<_> = passive_tree_annotations(doc, data)?
        .timeless_nodes
        .into_iter()
        .map(|node| (node.node_id, node.display_name))
        .collect();
    let name = || "Legion abyss_notable_1".to_owned();
    assert_eq!(
        conquered,
        [(ALLOCATED_NOTABLE, name()), (OTHER_NOTABLE, name())]
    );
    Ok(())
}

#[test]
fn allocated_only_reads_the_allocated_notables() -> TestResult {
    let mut request = request(vec![filter("abyss_notable_1", 0.0)]);
    request.allocated_only = true;
    let found = state()?.find_timeless_seeds(&request)?;
    assert!(
        found
            .results
            .iter()
            .flat_map(|seed| &seed.matches)
            .all(|matched| matched.node_id == ALLOCATED_NOTABLE)
    );
    // Each seed gives one of two notables with the same spawn weight.
    assert!((15_000..16_000).contains(&found.total_matches));
    Ok(())
}

#[test]
fn fallback_weights_measure_each_notable_once() -> TestResult {
    let weights = state()?.timeless_fallback_weights(&TimelessFallbackWeightsRequest {
        jewel_type: UNDYING_HATE,
        stat: "Life".to_owned(),
    })?;
    let ids: Vec<_> = weights.iter().map(|found| found.mod_id.as_str()).collect();
    assert_eq!(ids, ["abyss_notable_1"]);
    assert!(weights[0].weight > 0.0);
    assert!(weights[0].second_weight.abs() < f64::EPSILON);
    Ok(())
}

#[test]
fn jewels_and_sockets_of_the_other_game_are_errors() -> TestResult {
    let state = state()?;
    assert!(state.timeless_finder_catalog(1).is_err());
    let mut wrong = request(vec![filter("abyss_notable_1", 0.0)]);
    wrong.socket_node_id = SINISTER_SOCKET;
    assert!(state.find_timeless_seeds(&wrong).is_err());
    let mut wrong = request(vec![filter("kalguur_notable1", 0.0)]);
    assert!(state.find_timeless_seeds(&wrong).is_err());
    wrong.filters = vec![filter("abyss_notable_1", 0.0)];
    wrong.conqueror = "Vorana".to_owned();
    assert!(state.find_timeless_seeds(&wrong).is_err());
    Ok(())
}

#[test]
fn a_search_needs_the_latest_tree() -> TestResult {
    let found =
        state_with_tree("0_5")?.find_timeless_seeds(&request(vec![filter("abyss_notable_1", 1.0)]));
    assert!(found.is_err_and(|err| err.to_string().contains("latest passive tree")));
    Ok(())
}
