//! `Total Minimum Weight` of the seed search.

use super::TimelessSeedSearchRequest;
use super::tests::{TestResult, filter, finder_state, request};
use crate::{BuildError, TimelessSeedSearchResult};

fn seeds(result: &TimelessSeedSearchResult) -> Vec<u32> {
    result.results.iter().map(|found| found.seed).collect()
}

#[test]
fn total_minimum_weight_leaves_out_the_seeds_that_score_less() -> TestResult {
    let (state, _tables) = finder_state("total-minimum")?;
    let at_least = |weight: f64| TimelessSeedSearchRequest {
        total_minimum_weight: Some(weight),
        ..request(vec![filter("karui_notable_strength", 0.0)], false)
    };
    let result = state.find_timeless_seeds(&at_least(2.0))?;
    assert_eq!(result.total_matches, 1);
    assert_eq!(seeds(&result), [12000]);
    let result = state.find_timeless_seeds(&at_least(1.0))?;
    assert_eq!(seeds(&result), [12000, 10500]);
    for invalid in [-1.0, f64::NAN] {
        assert!(matches!(
            state.find_timeless_seeds(&at_least(invalid)),
            Err(BuildError::InvalidInput(_))
        ));
    }
    Ok(())
}
