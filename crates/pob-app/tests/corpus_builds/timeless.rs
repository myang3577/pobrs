//! Fallback weights of the timeless jewel finder (`setupFallbackWeights`) on corpus builds.

use pob_app::TimelessFallbackWeightsRequest;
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
