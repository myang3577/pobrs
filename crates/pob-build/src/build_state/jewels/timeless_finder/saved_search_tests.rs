//! How saved desired rows affect fallback and seed scoring.

use super::tests::{TestResult, filter, finder_state, request};

#[test]
fn an_unweighted_desired_id_still_blocks_its_fallback() -> TestResult {
    let (state, _tables) = finder_state("unweighted-desired")?;
    let mut search = request(Vec::new(), false);
    let id = "karui_notable_strength";
    search.fallback_filters.push(filter(id, 0.0));
    assert_eq!(state.find_timeless_seeds(&search)?.total_matches, 2);
    search.unweighted_desired_ids.push(id.to_owned());
    let result = state.find_timeless_seeds(&search)?;
    assert_eq!(result.total_matches, 0);
    assert_eq!(result.results, []);
    Ok(())
}

#[test]
fn a_negative_desired_weight_reduces_the_seed_score() -> TestResult {
    let (state, _tables) = finder_state("signed-desired")?;
    let mut strength = filter("karui_notable_strength", 0.0);
    strength.weight = 2.0;
    let mut dexterity = filter("karui_notable_add_dexterity", 0.0);
    dexterity.weight = -0.25;
    dexterity.second_weight = -0.5;
    let result = state.find_timeless_seeds(&request(vec![strength, dexterity], false))?;
    assert_eq!(result.total_matches, 2);
    assert_eq!(
        result
            .results
            .iter()
            .map(|row| (row.seed, row.total_score))
            .collect::<Vec<_>>(),
        [(12000, 4.0), (10500, 1.75)]
    );
    Ok(())
}
