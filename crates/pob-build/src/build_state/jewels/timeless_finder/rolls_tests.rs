//! Glorious Vanity and the Abyss jewels roll the stats of their Legion passives: the search
//! weighs each roll, and a fallback weight measures one point of a roll (`setupFallbackWeights`).

use pob_data_gen::game_data::LegionNodeDef;
use pob_poe1::calc::TimelessModRef;

use super::score::hit_score;
use super::tests::{TestResult, finder_state};
use super::*;

fn fallback(stat: &str) -> TimelessFallbackWeightsRequest {
    TimelessFallbackWeightsRequest {
        jewel_type: 1,
        stat: stat.to_owned(),
    }
}

#[test]
fn a_fallback_weight_measures_one_point_of_each_roll() -> TestResult {
    let (state, _tables) = finder_state("fallback-rolls")?;
    // "Vaal Rolls" rolls Strength and Dexterity. The build has 39 Strength and 14 Dexterity: a
    // roll of 100 gives 100 * 100 / 39 / 100 and 100 * 100 / 14 / 100.
    let expected = |weight, second_weight| {
        vec![TimelessModFilter {
            mod_id: "vaal_notable_rolls".to_owned(),
            weight,
            second_weight,
            min_weight: 0.0,
        }]
    };
    assert_eq!(
        state.timeless_fallback_weights(&fallback("Str"))?,
        expected(2.564, 0.0)
    );
    assert_eq!(
        state.timeless_fallback_weights(&fallback("Dex"))?,
        expected(0.0, 7.143)
    );
    Ok(())
}

#[test]
fn a_match_weighs_the_rolls_of_its_first_two_stats() {
    let def = LegionNodeDef {
        id: "vaal_notable_rolls".to_owned(),
        name: "Vaal Rolls".to_owned(),
        stat_lines: Vec::new(),
        sorted_stats: Vec::new(),
        stats: Vec::new(),
    };
    let found = |rolls| TimelessModRef {
        def: &def,
        replaces: true,
        rolls,
    };
    assert!((hit_score([2.0, 3.0], &found([Some(12.0), Some(7.0)])) - 45.0).abs() < 1e-12);
    assert!((hit_score([2.0, 3.0], &found([Some(15.0), None])) - 30.0).abs() < 1e-12);
    // A passive without rolls scores the first weight.
    assert!((hit_score([2.0, 3.0], &found([None, None])) - 2.0).abs() < 1e-12);
}
