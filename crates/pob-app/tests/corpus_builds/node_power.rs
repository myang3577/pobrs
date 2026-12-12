//! Node power (`CalcsTab:PowerBuilder`) on corpus builds.

use pob_app::{NodePowerRequest, NodePowerResult, PowerMetric};
use pob_core::Game;

use crate::TestResult;
use crate::corpus::build;

fn request(stat: &str, max_depth: Option<u32>) -> NodePowerRequest {
    NodePowerRequest {
        metric: PowerMetric::Stat(stat.to_owned()),
        max_depth,
        weapon_set: 0,
    }
}

/// Power of the unallocated node `node_id`, or `None` without an entry.
fn power(result: &NodePowerResult, node_id: u32) -> Option<f64> {
    result
        .entries
        .iter()
        .find(|entry| entry.node_id == node_id && entry.mastery_effect.is_none())
        .map(|entry| entry.power)
}

fn assert_near(actual: Option<f64>, expected: f64) {
    let actual = actual.unwrap_or(f64::NAN);
    assert!(
        (actual - expected).abs() <= expected.abs() * 1e-3,
        "{actual} != {expected}"
    );
}

#[test]
fn full_dps_without_full_dps_skills_is_the_combined_damage() -> TestResult {
    // No skill group of this build is in Full DPS.
    let Some(state) = build(Game::Poe1, "pobbin_mFd6odfh1yun")? else {
        return Ok(());
    };
    let result = state
        .node_power_snapshot()?
        .compute(&request("FullDPS", Some(1)))?;
    // Upstream: "Poison Chance" gives +1,081,167.
    assert_near(power(&result, 1648), 1_081_167.0);
    Ok(())
}
