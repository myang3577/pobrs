//! Timeless jewel seed finder: catalog, parallel search, and the jewel of a found seed, with a
//! tiny Lethal Pride lookup table in a temporary directory.

use pob_core::Game;
use pob_data_gen::game_data::{
    LegionData, LegionNodeDef, LegionStat, TimelessIndex, TimelessLuts, TimelessNodeIndex,
};
use serde_json::{Value, json};

use super::*;
use crate::tests::{TempDir, data_with_tree};
use crate::{evaluate_build, passive_tree_annotations};

pub(super) type TestResult = Result<(), Box<dyn std::error::Error>>;

/// Number of seeds of Lethal Pride (10000 to 18000).
const SEEDS: usize = 8001;

/// Test node specification: `(id, name, kind, ascendancy, x, y, stat)`.
type TestNode = (
    u32,
    &'static str,
    &'static str,
    Option<&'static str>,
    f64,
    f64,
    &'static str,
);

/// Socket 10 is at the origin. Notables 15 and 16 are in its Large radius, notable 14 is not.
/// Notable 16 is next to notable 15.
/// Keystone 22 is closer to socket 10 than keystone 21. Socket 29712 is a child cluster expansion
/// socket; socket 99 is a Primalist Charm Socket. Keystone 10661 sits within Large radius of
/// fixed-area socket 54127. Small passives 17 and 18 are in the Large radius of socket 10.
const NODES: [TestNode; 15] = [
    (1, "Start", "class_start", None, -9000.0, 0.0, ""),
    (10, "Jewel Socket", "jewel_socket", None, 0.0, 0.0, ""),
    (
        15,
        "Heavy Buffer",
        "notable",
        None,
        0.0,
        -500.0,
        "+7 to Strength",
    ),
    (
        16,
        "Far Notable",
        "notable",
        None,
        0.0,
        500.0,
        "+7 to Strength",
    ),
    (
        17,
        "Strength",
        "normal",
        None,
        500.0,
        500.0,
        "+10 to Strength",
    ),
    (
        18,
        "Life",
        "normal",
        None,
        -500.0,
        0.0,
        "+10 to maximum Life",
    ),
    (21, "Far Keystone", "keystone", None, 1200.0, 0.0, ""),
    (22, "Iron Grip", "keystone", None, 600.0, 0.0, ""),
    (
        14,
        "Outside",
        "notable",
        None,
        0.0,
        9000.0,
        "+7 to Strength",
    ),
    (
        29712,
        "Medium Jewel Socket",
        "jewel_socket",
        None,
        0.0,
        0.0,
        "",
    ),
    (
        99,
        "Charm Socket",
        "jewel_socket",
        Some("Primalist"),
        0.0,
        0.0,
        "",
    ),
    (
        26725,
        "Basic Jewel Socket",
        "jewel_socket",
        None,
        9000.0,
        0.0,
        "",
    ),
    (
        54127,
        "Basic Jewel Socket",
        "jewel_socket",
        None,
        9000.0,
        4000.0,
        "",
    ),
    (10661, "Iron Reflexes", "keystone", None, 9000.0, 5773.0, ""),
    (
        7960,
        "Large Jewel Socket",
        "jewel_socket",
        None,
        9000.0,
        8000.0,
        "",
    ),
];

pub(super) const BUILD: &str = "<PathOfBuilding><Build level=\"90\" className=\"Marauder\"/>\
     <Tree activeSpec=\"1\"><Spec classId=\"1\" treeVersion=\"3_30\" nodes=\"1,10,15\"/></Tree>\
     <Items activeItemSet=\"1\"><ItemSet id=\"1\"/></Items>\
     <Config activeConfigSet=\"1\"><ConfigSet id=\"1\"/></Config></PathOfBuilding>";

fn legion_def(id: &str, line: &str) -> LegionNodeDef {
    LegionNodeDef {
        id: id.to_owned(),
        name: format!("Legion {id}"),
        stat_lines: vec![line.to_owned()],
        sorted_stats: Vec::new(),
        stats: Vec::new(),
    }
}

/// A Glorious Vanity passive that rolls two stats.
fn vaal_rolls_def() -> LegionNodeDef {
    let stat = |key: &str, index| LegionStat {
        key: key.to_owned(),
        index,
        min: 10.0,
        max: 20.0,
        fmt: "d".to_owned(),
    };
    LegionNodeDef {
        id: "vaal_notable_rolls".to_owned(),
        name: "Vaal Rolls".to_owned(),
        stat_lines: vec![
            "+(10-20) to Strength".to_owned(),
            "+(10-20) to Dexterity".to_owned(),
        ],
        sorted_stats: vec!["str".to_owned(), "dex".to_owned()],
        stats: vec![stat("str", 1), stat("dex", 2)],
    }
}

/// Karui, Vaal, Templar, and Abyss Legion passives.
fn legion_data() -> LegionData {
    LegionData {
        nodes: vec![
            legion_def("karui_notable_strength", "+30 to Strength"),
            legion_def("karui_keystone_1", "+50 to Strength"),
            legion_def("maraketh_notable_dexterity", "+30 to Dexterity"),
            LegionNodeDef {
                id: "abyss_murderous_keystone".to_owned(),
                name: "Overwhelming Hate".to_owned(),
                stat_lines: Vec::new(),
                sorted_stats: Vec::new(),
                stats: Vec::new(),
            },
            LegionNodeDef {
                id: "abyss_searching_keystone".to_owned(),
                name: "Weighted Exchange".to_owned(),
                stat_lines: Vec::new(),
                sorted_stats: Vec::new(),
                stats: Vec::new(),
            },
            LegionNodeDef {
                id: "abyss_hypnotic_keystone".to_owned(),
                name: "Reconstructed Essence".to_owned(),
                stat_lines: Vec::new(),
                sorted_stats: Vec::new(),
                stats: Vec::new(),
            },
            LegionNodeDef {
                id: "abyss_ghastly_keystone".to_owned(),
                name: "The Loyal Few".to_owned(),
                stat_lines: Vec::new(),
                sorted_stats: Vec::new(),
                stats: Vec::new(),
            },
            legion_def("templar_notable_zeal", "10% increased Area of Effect"),
            vaal_rolls_def(),
        ],
        additions: vec![
            legion_def("unused_0", "+1 to Strength"),
            legion_def("unused_1", "+1 to Strength"),
            legion_def("karui_notable_add_dexterity", "+12 to Dexterity"),
            legion_def("karui_notable_add_strength", "+20 to Strength"),
            legion_def("templar_notable_devotion", "+5 to Devotion"),
        ],
        ..LegionData::default()
    }
}

/// A `PoE` 1 test data with the test nodes, Karui Legion passives, and a Lethal Pride table.
/// Seed 12000 replaces both notables with `karui_notable_strength`, seed 10500 only notable 15,
/// and seed 13000 adds `karui_notable_add_strength` to notable 16. Every other seed adds
/// `karui_notable_add_dexterity`. A Militant Faith table adds `templar_notable_devotion`, but seed
/// 3000 replaces notable 15 and seed 4000 notable 16 with `templar_notable_zeal`.
/// A build with the finder tables in a new temporary directory `name`, which the drop of the
/// returned [`TempDir`] removes.
pub(super) fn finder_state(
    name: &str,
) -> Result<(BuildState, TempDir), Box<dyn std::error::Error>> {
    let nodes: Vec<Value> = NODES
        .iter()
        .map(|&(id, name, kind, asc, _, _, stats)| {
            json!({"mastery_effect_ids": [], "unlock_nodes": [], "free_allocate": false, "id": id, "name": name, "kind": kind, "ascendancy_name": asc,
                   "class_start_index": null, "group_id": id, "orbit": 0, "orbit_index": 0,
                   "out_edges": if id == 15 { vec![16] } else { vec![] }, "in_edges": [],
                   "stats": if stats.is_empty() { vec![] } else { vec![stats] },
                   "grant_passive_points": 0})
        })
        .collect();
    let groups: Vec<Value> = NODES
        .iter()
        .map(|&(id, _, _, _, x, y, _)| json!({"id": id, "x": x, "y": y, "orbits": [0], "nodes": [id]}))
        .collect();
    let mut game_data = data_with_tree(
        Game::Poe1,
        json!({
            "game": "poe1", "tree_version": "3_30", "upstream_commit": "test",
            "classes": [{"id": 1, "name": "Marauder", "base_str": 32, "base_dex": 14,
                         "base_int": 14, "start_node": 1, "ascendancies": []}],
            "groups": groups, "nodes": nodes, "mastery_effects": {},
        }),
    )?;
    game_data.data.legion = legion_data();
    let index = |id, index| TimelessNodeIndex { id, index, size: 1 };
    game_data.data.timeless_index = TimelessIndex {
        size: 2,
        size_notable: 1,
        nodes: vec![index(15, 0), index(16, 1)],
        local_to_global: vec![
            vec![[0, 337], [1, 338]],
            vec![[0, 337], [1, 338]],
            vec![[0, 337], [1, 338]],
            vec![[0, 344]],
            vec![[0, 337], [1, 338]],
            vec![[0, 337], [1, 338]],
        ],
    };
    let tables = TempDir::new(&format!("finder_{name}"))?;
    let dir = &tables.0;
    let mut table = vec![2_u8; SEEDS * 2];
    table[2000] = 0;
    table[500] = 0;
    table[SEEDS + 2000] = 0;
    table[SEEDS + 3000] = 3;
    pob_fixtures::write_timeless_table(&dir.join("LethalPride.zip"), &table)?;
    let mut faith = vec![4_u8; SEEDS * 2];
    faith[1000] = 0;
    faith[SEEDS + 2000] = 0;
    pob_fixtures::write_timeless_table(&dir.join("MilitantFaith.zip"), &faith)?;
    game_data.data.timeless = TimelessLuts::new(dir.clone());
    let mut state = BuildState::new();
    state.load_game_data(game_data);
    state.import_build(BUILD)?;
    Ok((state, tables))
}

pub(super) fn filter(mod_id: &str, min_weight: f64) -> TimelessModFilter {
    TimelessModFilter {
        mod_id: mod_id.to_owned(),
        weight: 1.0,
        second_weight: 1.0,
        min_weight,
    }
}

pub(super) fn request(
    filters: Vec<TimelessModFilter>,
    allocated_only: bool,
) -> TimelessSeedSearchRequest {
    TimelessSeedSearchRequest {
        jewel_type: 2,
        socket_node_id: 10,
        conqueror: "Kaom".to_owned(),
        filters,
        fallback_filters: Vec::new(),
        unweighted_desired_ids: Vec::new(),
        allocated_only,
        node_distance: 0,
        protected_nodes: Vec::new(),
        total_minimum_weight: None,
    }
}

fn seeds(result: &TimelessSeedSearchResult) -> Vec<(u32, usize)> {
    result
        .results
        .iter()
        .map(|found| (found.seed, found.matched_count))
        .collect()
}

/// The sockets of the test tree: only socket 10 is allocated, with notable 15 in its radius.
fn expected_sockets() -> [TimelessSocketOption; 4] {
    [
        TimelessSocketOption {
            node_id: 10,
            label: "Jewel Socket 10 (Iron Grip)".to_owned(),
            allocated: true,
            notables_in_radius: 2,
            allocated_notables_in_radius: 1,
            current_jewel: None,
            allocated_notables: vec![TimelessNodeOption {
                node_id: 15,
                name: "Heavy Buffer".to_owned(),
            }],
        },
        TimelessSocketOption {
            node_id: 7960,
            label: "Jewel Socket 7960 (Templar/Witch)".to_owned(),
            allocated: false,
            notables_in_radius: 0,
            allocated_notables_in_radius: 0,
            current_jewel: None,
            allocated_notables: Vec::new(),
        },
        TimelessSocketOption {
            node_id: 26725,
            label: "Jewel Socket 26725 (Marauder)".to_owned(),
            allocated: false,
            notables_in_radius: 0,
            allocated_notables_in_radius: 0,
            current_jewel: None,
            allocated_notables: Vec::new(),
        },
        TimelessSocketOption {
            node_id: 54127,
            label: "Jewel Socket 54127 (Duelist)".to_owned(),
            allocated: false,
            notables_in_radius: 0,
            allocated_notables_in_radius: 0,
            current_jewel: None,
            allocated_notables: Vec::new(),
        },
    ]
}

#[test]
fn catalog_lists_types_sockets_and_searchable_mods() -> TestResult {
    let (state, _tables) = finder_state("catalog")?;
    let catalog = state.timeless_finder_catalog(2)?;
    assert_eq!(catalog.jewel_types.len(), 11);
    for legion_type in &catalog.jewel_types[..6] {
        assert_eq!(legion_type.conquerors.len(), 3);
    }
    let lethal_pride = &catalog.jewel_types[1];
    assert_eq!(
        (lethal_pride.seed_min, lethal_pride.seed_max),
        (10000, 18000)
    );
    assert!(lethal_pride.conquerors.iter().all(|c| c.lut_available));
    assert_eq!(
        lethal_pride.conquerors[0].variant_text,
        "Kaom (Legion karui_keystone_1)"
    );
    assert!(!catalog.jewel_types[0].conquerors[0].lut_available);
    assert_eq!(catalog.jewel_types[4].seed_step, 20);
    let abyss_variants: Vec<_> = catalog.jewel_types[6..]
        .iter()
        .map(|kind| {
            (
                kind.conquerors[0].keystone.as_deref(),
                kind.conquerors[0].variant_text.as_str(),
            )
        })
        .collect();
    assert_eq!(
        abyss_variants,
        [
            (Some("Overwhelming Hate"), "Tecrod (Overwhelming Hate)"),
            (Some("Weighted Exchange"), "Ulaman (Weighted Exchange)"),
            (
                Some("Reconstructed Essence"),
                "Kurgal (Reconstructed Essence)"
            ),
            (Some("The Loyal Few"), "Amanamu (The Loyal Few)"),
            (None, "Zorath"),
        ]
    );
    // Child expansion socket 29712 and Primalist Charm socket 99 are excluded; socket 10 picks the
    // nearest keystone (22, Iron Grip), while fixed sockets keep upstream area names even when a
    // keystone (10661, Iron Reflexes) sits inside Large radius of socket 54127.
    let tree = state.active_tree()?.ok_or("missing tree")?;
    let data = &state.game_data(Game::Poe1).ok_or("missing game data")?.data;
    assert!(
        timeless_radius_nodes_with(&TreeGeometry::new(tree), (data, tree), 54127).contains(&10661),
        "Iron Reflexes must be inside socket 54127 Large radius"
    );
    assert_eq!(catalog.sockets, expected_sockets());
    let ids: Vec<_> = catalog
        .searchable_mods
        .iter()
        .map(|m| m.id.as_str())
        .collect();
    assert_eq!(
        ids,
        [
            "total_strength",
            "karui_notable_add_dexterity",
            "karui_notable_strength"
        ]
    );
    assert!(state.timeless_finder_catalog(12).is_err());
    Ok(())
}

#[test]
fn search_ranks_by_score_then_matches_then_seed() -> TestResult {
    let (state, _tables) = finder_state("rank")?;
    let result =
        state.find_timeless_seeds(&request(vec![filter("karui_notable_strength", 0.0)], false))?;
    assert_eq!(result.seeds_scanned, SEEDS);
    assert_eq!(result.total_matches, 2);
    assert_eq!(seeds(&result), [(12000, 2), (10500, 1)]);
    let found = &result.results[0].matches[0];
    assert_eq!(found.node_id, 15);
    assert_eq!(found.original_name, "Heavy Buffer");
    assert!(found.allocated && found.is_replacement);
    assert_eq!(found.mod_name, "Legion karui_notable_strength");
    assert_eq!(found.stat_lines, ["+30 to Strength"]);
    // Only notable 15 is allocated, so both seeds score 1 and the lower seed wins.
    let result =
        state.find_timeless_seeds(&request(vec![filter("karui_notable_strength", 0.0)], true))?;
    assert_eq!(seeds(&result), [(10500, 1), (12000, 1)]);
    let result =
        state.find_timeless_seeds(&request(vec![filter("karui_notable_strength", 2.0)], false))?;
    assert_eq!(seeds(&result), [(12000, 2)]);
    let result = state.find_timeless_seeds(&request(
        vec![filter("karui_notable_add_dexterity", 0.0)],
        false,
    ))?;
    assert_eq!(result.total_matches, SEEDS - 1);
    assert_eq!(result.results.len(), 50);
    assert_eq!(seeds(&result)[0], (10000, 2));
    Ok(())
}

#[test]
fn applied_top_seed_conquers_the_matched_notable() -> TestResult {
    let (mut state, _tables) = finder_state("apply")?;
    let game_data = state.game_data_shared(Game::Poe1).ok_or("no game data")?;
    let before = evaluate_build(state.active_build_ref()?, &game_data)?;
    let result =
        state.find_timeless_seeds(&request(vec![filter("karui_notable_strength", 0.0)], false))?;
    let top = result.results.first().ok_or("no seed")?;
    let applied = state.apply_timeless_seed(&ApplyTimelessSeedRequest {
        jewel_type: 2,
        socket_node_id: 10,
        seed: top.seed,
        conqueror: "Kaom".to_owned(),
        socket_jewel: true,
        devotion_variants: [1, 1],
    })?;
    assert!(applied.socketed);
    let doc = state.active_build_ref()?;
    let item = doc
        .items
        .iter()
        .find(|item| item.id == applied.item_id)
        .ok_or("no item")?;
    assert!(
        item.text
            .contains("Commanded leadership over 12000 warriors under Kaom")
    );
    let after = evaluate_build(doc, &game_data)?;
    // Heavy Buffer gives +30 instead of +7 Strength.
    assert_eq!(
        after
            .stat("Str")
            .zip(before.stat("Str"))
            .map(|(a, b)| a - b),
        Some(23.0)
    );
    let annotations = passive_tree_annotations(doc, &game_data)?;
    let conquered = annotations
        .timeless_nodes
        .iter()
        .find(|node| node.node_id == top.matches[0].node_id)
        .ok_or("no annotation")?;
    assert_eq!(conquered.display_name, top.matches[0].mod_name);
    assert_eq!(conquered.stats, top.matches[0].stat_lines);
    assert!(conquered.replaced);
    assert_eq!(conquered.jewel_name, "Lethal Pride, Timeless Jewel");
    let catalog = state.timeless_finder_catalog(2)?;
    assert_eq!(
        catalog.sockets[0].current_jewel.as_deref(),
        Some("Lethal Pride")
    );
    // Each apply adds a new item, which takes the socket (`AddItem`), and is one undo step.
    let replaced = state.apply_timeless_seed(&ApplyTimelessSeedRequest {
        jewel_type: 2,
        socket_node_id: 10,
        seed: 10500,
        conqueror: "Akoya".to_owned(),
        socket_jewel: true,
        devotion_variants: [1, 1],
    })?;
    assert_ne!(replaced.item_id, applied.item_id);
    let doc = state.active_build_ref()?;
    assert_eq!(doc.items.len(), 2);
    let socketed = active_spec(doc).and_then(|spec| spec.sockets.get(&10).copied());
    assert_eq!(socketed, Some(replaced.item_id));
    state.undo()?;
    state.undo()?;
    let doc = state.active_build_ref()?;
    assert_eq!(doc.items.len(), 0);
    assert!(active_spec(doc).is_some_and(|spec| spec.sockets.is_empty()));
    Ok(())
}
