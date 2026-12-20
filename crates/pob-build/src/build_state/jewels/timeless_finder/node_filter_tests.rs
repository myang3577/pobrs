//! `Filter Nodes`, `Node Distance`, and the protected passives of the timeless jewel finder.

use pob_data_gen::game_data::LegionNodeDef;
use pob_poe1::calc::{TimelessModRef, TimelessSeedNode};

use super::score::Protection;
use super::tests::{TestResult, filter, finder_state, request};
use super::*;

fn matched(result: &TimelessSeedSearchResult, seed: u32) -> Option<usize> {
    result
        .results
        .iter()
        .find(|found| found.seed == seed)
        .map(|found| found.matched_count)
}

#[test]
fn node_distance_adds_the_unallocated_passives_within_reach() -> TestResult {
    let (state, _tables) = finder_state("distance")?;
    let mut search = request(vec![filter("karui_notable_strength", 1.0)], true);

    // Seed 12000 replaces both notables, but only notable 15 is allocated.
    let allocated = state.find_timeless_seeds(&search)?;
    search.node_distance = 1;
    let near = state.find_timeless_seeds(&search)?;
    search.allocated_only = false;
    search.node_distance = 0;
    let every = state.find_timeless_seeds(&search)?;

    assert_eq!(matched(&allocated, 12000), Some(1));
    assert_eq!(matched(&near, 12000), Some(2));
    assert_eq!(matched(&every, 12000), Some(2));
    search.node_distance = 11;
    assert!(state.find_timeless_seeds(&search).is_err());
    Ok(())
}

#[test]
fn only_militant_faith_and_reclaimed_malevolence_protect_allocated_passives() -> TestResult {
    let (state, _tables) = finder_state("protect")?;
    let mut search = request(vec![filter("karui_notable_strength", 1.0)], true);
    search.protected_nodes = vec![15];

    // Lethal Pride cannot protect a passive.
    let lethal_pride = state.find_timeless_seeds(&search).map(drop);
    search.jewel_type = 4;
    search.conqueror = "Avarius".to_owned();
    search.filters = Vec::new();
    search.protected_nodes = vec![16];
    let unallocated = state.timeless_search_snapshot(&search).map(drop);

    assert!(lethal_pride.is_err());
    assert!(unallocated.is_err());
    Ok(())
}

#[test]
fn militant_faith_drops_only_a_replacement_and_malevolence_any_change() {
    let def = LegionNodeDef {
        id: "templar_notable".to_owned(),
        name: "Templar".to_owned(),
        stat_lines: Vec::new(),
        sorted_stats: Vec::new(),
        stats: Vec::new(),
    };
    let node = |node_id, replaces| TimelessSeedNode {
        node_id,
        mods: vec![TimelessModRef {
            def: &def,
            replaces,
            rolls: [None, None],
        }],
    };
    let faith = Protection::new(&[15], false);
    let malevolence = Protection::new(&[15], true);

    assert!(faith.breaks(&node(15, true)));
    assert!(!faith.breaks(&node(15, false)));
    assert!(!faith.breaks(&node(16, true)));
    assert!(malevolence.breaks(&node(15, false)));
}
