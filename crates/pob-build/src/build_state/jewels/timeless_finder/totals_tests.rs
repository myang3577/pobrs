//! `Total Strength`, `Total Dexterity`, and `Total Devotion`, and the Devotion that Militant Faith
//! counts for protected notables (`searchSingleSocket` of `FindTimelessJewel`).

use super::tests::{BUILD, TestResult, filter, finder_state, request};
use super::*;

/// Seed, score, and number of matches of each result.
fn scores(result: &TimelessSeedSearchResult) -> Vec<(u32, f64, usize)> {
    result
        .results
        .iter()
        .map(|found| (found.seed, found.total_score, found.matched_count))
        .collect()
}

fn militant_faith(
    filters: Vec<TimelessModFilter>,
    allocated_only: bool,
) -> TimelessSeedSearchRequest {
    TimelessSeedSearchRequest {
        jewel_type: 4,
        conqueror: "Avarius".to_owned(),
        ..request(filters, allocated_only)
    }
}

#[test]
fn total_strength_counts_the_notables_and_the_small_passives() -> TestResult {
    let (state, _tables) = finder_state("total-strength")?;
    let result = state.find_timeless_seeds(&request(vec![filter("total_strength", 0.0)], false))?;

    // Seed 13000 adds 20 Strength to notable 16. Each seed adds 2 Strength to small passive 17
    // (`Strength`) and 4 to small passive 18: upstream scores 20 + 2 + 4.
    assert_eq!(result.total_matches, 8001);
    assert_eq!(scores(&result)[..2], [(13000, 26.0, 1), (10000, 6.0, 0)]);
    let found = &result.results[0].matches[0];
    assert_eq!(
        (found.node_id, found.mod_id.as_str()),
        (16, "total_strength")
    );

    // Only allocated passives count: none gets Strength.
    let result = state.find_timeless_seeds(&request(vec![filter("total_strength", 0.0)], true))?;
    assert_eq!(result.total_matches, 0);
    // The total replaces the additions that it sums.
    assert!(
        state
            .find_timeless_seeds(&request(
                vec![filter("karui_notable_add_strength", 0.0)],
                false
            ))
            .is_err()
    );
    Ok(())
}

#[test]
fn total_devotion_counts_militant_faith_points() -> TestResult {
    let (state, _tables) = finder_state("total-devotion")?;
    let result =
        state.find_timeless_seeds(&militant_faith(vec![filter("total_devotion", 0.0)], false))?;

    // Notables get 5 Devotion, the attribute passive 10, the other small passive 5.
    assert_eq!(result.total_matches, 8001);
    assert_eq!(scores(&result)[0], (2000, 25.0, 2));
    // Seeds 3000 and 4000 replace a notable, so it gets no Devotion and the seed scores 20, under
    // the Minimum Node Weight.
    let result =
        state.find_timeless_seeds(&militant_faith(vec![filter("total_devotion", 25.0)], false))?;
    assert_eq!(result.total_matches, 7999);
    Ok(())
}

#[test]
fn militant_faith_counts_the_devotion_of_protected_notables() -> TestResult {
    let (state, _tables) = finder_state("protect-devotion")?;
    let mut search = militant_faith(vec![filter("templar_notable_zeal", 0.0)], true);
    let unprotected = state.find_timeless_seeds(&search)?;
    search.protected_nodes = vec![15];
    let protected = state.find_timeless_seeds(&search)?;

    // Seed 3000 replaces notable 15, the only allocated notable.
    assert_eq!(scores(&unprotected), [(3000, 1.0, 1)]);
    // Protected, seed 3000 drops, and each other seed keeps 5 Devotion at weight 0.1.
    assert_eq!(protected.total_matches, 8000);
    assert_eq!(scores(&protected)[0], (2000, 0.5, 1));
    assert_eq!(protected.results[0].matches[0].mod_id, "total_devotion");
    Ok(())
}

#[test]
fn militant_faith_needs_a_score_of_one_while_it_protects_some_notables() -> TestResult {
    let (mut state, _tables) = finder_state("protect-min")?;
    state.import_build(&BUILD.replace("nodes=\"1,10,15\"", "nodes=\"1,10,15,16\""))?;
    let mut search = militant_faith(vec![filter("templar_notable_zeal", 0.0)], true);
    search.protected_nodes = vec![15];
    let result = state.find_timeless_seeds(&search)?;

    // Only seed 4000 replaces notable 16, and notable 15 keeps 5 Devotion: 1 + 0.5.
    assert_eq!(scores(&result), [(4000, 1.5, 2)]);

    // With every allocated notable protected, the filters need no score.
    search.protected_nodes = vec![15, 16];
    let result = state.find_timeless_seeds(&search)?;
    assert_eq!(result.total_matches, 7999);
    Ok(())
}
