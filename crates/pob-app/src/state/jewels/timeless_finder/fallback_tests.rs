//! Fallback weights of the timeless jewel finder (`generateFallbackWeights`) and the search that
//! uses them for the Legion passives that its filters leave out.

use super::tests::{TestResult, filter, finder_state, request};
use super::*;

fn weights(jewel_type: u8, stat: &str) -> TimelessFallbackWeightsRequest {
    TimelessFallbackWeightsRequest {
        jewel_type,
        stat: stat.to_owned(),
    }
}

fn weight(mod_id: &str, weight: f64) -> TimelessModFilter {
    TimelessModFilter {
        mod_id: mod_id.to_owned(),
        weight,
        min_count: 0,
    }
}

#[test]
fn fallback_weights_are_the_relative_gain_of_the_stat() -> TestResult {
    let state = finder_state("fallback-weights")?;
    let generated = state.timeless_fallback_weights(&weights(2, "Str"))?;

    // The build has 39 Strength: 32 of the class and 7 of notable 15. `Total Strength` weighs
    // one point (+20 Strength / 20), `+30 to Strength` 30 points, and `+12 to Dexterity` none:
    // 100 * gain / 39, rounded to 3 decimals.
    assert_eq!(
        generated,
        [
            weight("total_strength", 2.564),
            weight("karui_notable_strength", 76.923)
        ]
    );
    // No passive changes Mana, and Glorious Vanity rolls its stats.
    assert_eq!(state.timeless_fallback_weights(&weights(2, "Mana"))?, []);
    assert!(state.timeless_fallback_weights(&weights(1, "Str")).is_err());
    assert!(state.timeless_fallback_weights(&weights(2, " ")).is_err());
    Ok(())
}

#[test]
fn fallback_filters_weigh_the_passives_that_the_filters_leave_out() -> TestResult {
    let state = finder_state("fallback-search")?;
    let mut search = request(vec![filter("karui_notable_strength", 0)], false);
    search.fallback_filters = vec![
        weight("karui_notable_strength", 50.0),
        weight("karui_notable_add_dexterity", -0.5),
    ];
    let result = state.find_timeless_seeds(&search)?;

    // The filter keeps its weight 1. Each other seed adds Dexterity to both notables: -1 in all,
    // so only the seeds of the filter are results.
    let scores: Vec<_> = result
        .results
        .iter()
        .map(|found| (found.seed, found.total_score))
        .collect();
    assert_eq!(scores, [(12000, 2.0), (10500, 0.5)]);

    // Fallback filters alone can search.
    search.filters = Vec::new();
    let result = state.find_timeless_seeds(&search)?;
    assert_eq!(result.results[0].seed, 12000);
    assert_eq!(result.results[0].total_score, 100.0);

    // Only a fallback weight can be negative.
    search.filters = vec![weight("karui_notable_strength", -1.0)];
    assert!(state.find_timeless_seeds(&search).is_err());
    Ok(())
}
