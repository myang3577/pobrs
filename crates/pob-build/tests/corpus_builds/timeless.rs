//! Search lists and fallback weights of the timeless jewel finder on corpus builds.

use pob_build::{TimelessFallbackWeightsRequest, TimelessModFilter, TimelessSeedSearchRequest};
use pob_core::Game;

use crate::TestResult;
use crate::corpus::build;

/// Lethal Pride and Glorious Vanity.
const LETHAL_PRIDE: u8 = 2;
const GLORIOUS_VANITY: u8 = 1;

fn request(jewel_type: u8, stat: &str) -> TimelessFallbackWeightsRequest {
    TimelessFallbackWeightsRequest {
        jewel_type,
        stat: stat.to_owned(),
    }
}

#[test]
fn full_dps_fallback_weights_without_full_dps_skills_use_the_combined_damage() -> TestResult {
    // No skill group of this build is in Full DPS.
    let Some(state) = build(Game::Poe1, "pobbin_mFd6odfh1yun")? else {
        return Ok(());
    };
    let weights = state.timeless_fallback_weights(&request(LETHAL_PRIDE, "FullDPS"))?;
    assert!(
        weights.iter().any(|weight| weight.weight > 0.0),
        "{weights:?}"
    );
    Ok(())
}

#[test]
fn glorious_vanity_fallback_weights_weigh_each_roll() -> TestResult {
    let Some(state) = build(Game::Poe1, "pobbin_mFd6odfh1yun")? else {
        return Ok(());
    };
    let weights =
        state.timeless_fallback_weights(&request(GLORIOUS_VANITY, "LifeRegenRecovery"))?;
    // "Vaal Life 1" rolls maximum Life, then Life Regeneration: both add to the regeneration.
    let life = weights
        .iter()
        .find(|weight| weight.mod_id == "vaal_notable_life_1")
        .ok_or(format!("no weight of vaal_notable_life_1 in {weights:?}"))?;
    assert!(life.weight > 0.0 && life.second_weight > 0.0, "{life:?}");
    Ok(())
}

fn filter(id: &str, weight: f64, min_weight: f64) -> TimelessModFilter {
    TimelessModFilter {
        mod_id: id.to_owned(),
        weight,
        second_weight: 0.0,
        min_weight,
    }
}

fn search(jewel_type: u8, socket_node_id: u32, conqueror: &str) -> TimelessSeedSearchRequest {
    TimelessSeedSearchRequest {
        jewel_type,
        socket_node_id,
        conqueror: conqueror.to_owned(),
        filters: Vec::new(),
        unweighted_desired_ids: Vec::new(),
        fallback_filters: Vec::new(),
        allocated_only: false,
        node_distance: 0,
        protected_nodes: Vec::new(),
        total_minimum_weight: None,
    }
}

#[test]
fn incomplete_glorious_vanity_row_suppresses_its_weighted_fallback() -> TestResult {
    let Some(state) = build(Game::Poe1, "pobbin_8kdqvrLk_OEi")? else {
        return Ok(());
    };
    let id = "vaal_notable_curse_1";
    let mut request = search(GLORIOUS_VANITY, 36634, "Doryani");
    request.fallback_filters.push(filter(id, 2.0, 1.0));
    assert_eq!(state.find_timeless_seeds(&request)?.total_matches, 1752);
    request.unweighted_desired_ids.push(id.to_owned());
    assert_eq!(state.find_timeless_seeds(&request)?.total_matches, 0);
    Ok(())
}

#[test]
fn brutal_restraint_signed_search_matches_upstream_count() -> TestResult {
    let Some(state) = build(Game::Poe1, "pobbin_GlAR21JdjdSZ")? else {
        return Ok(());
    };
    let mut request = search(3, 32763, "Asenath");
    request.filters = vec![
        filter("total_dexterity", 1.0, 0.0),
        filter("maraketh_notable_add_movement_speed", -0.25, 0.0),
    ];
    assert_eq!(state.find_timeless_seeds(&request)?.total_matches, 7501);
    Ok(())
}
