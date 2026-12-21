//! Node power (`CalcsTab:PowerBuilder`) on corpus builds.

use pob_build::{CancelToken, NodePowerEntry, NodePowerRequest, NodePowerResult, PowerMetric};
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

/// The entry of the node `node_id`, or `None` without one.
fn entry(result: &NodePowerResult, node_id: u32) -> Option<&NodePowerEntry> {
    result
        .entries
        .iter()
        .find(|entry| entry.node_id == node_id && entry.mastery_effect.is_none())
}

fn power(result: &NodePowerResult, node_id: u32) -> Option<f64> {
    entry(result, node_id).map(|entry| entry.power)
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
        .compute(&request("FullDPS", Some(1)), &CancelToken::new())?;
    // Upstream: "Poison Chance" gives +1,081,167.
    assert_near(power(&result, 1648), 1_081_167.0);
    Ok(())
}

#[test]
fn main_paths_start_from_weapon_set_passives() -> TestResult {
    let Some(state) = build(Game::Poe2, "pobbin_S4dRTgQGATwB")? else {
        return Ok(());
    };
    // Depth 5 is the default of `PoE` 2.
    let result = state
        .node_power_snapshot()?
        .compute(&request("Life", Some(5)), &CancelToken::new())?;
    // Upstream: node, points, and power. Upstream paths give the attribute nodes no attribute,
    // so the power per point is not compared. The Life values are below upstream's 50 and 17 from
    // the time of the quest reward options: the build has no quest reward nodes to replace them.
    for (node_id, points, life) in [(8791, 5, 45.0), (56910, 2, 14.0)] {
        let entry = entry(&result, node_id).ok_or(format!("no entry of {node_id}"))?;
        assert_eq!(entry.points, Some(points), "{entry:?}");
        assert_near(Some(entry.power), life);
    }
    Ok(())
}

#[test]
fn nodes_behind_a_locked_ascendancy_node_get_no_power() -> TestResult {
    // The build does not allocate the Oracle node 5571 that unlocks these nodes.
    let Some(state) = build(Game::Poe2, "pobbin_S4dRTgQGATwB")? else {
        return Ok(());
    };
    let result = state
        .node_power_snapshot()?
        .compute(&request("Life", None), &CancelToken::new())?;
    // "Strength and Spell Damage": upstream gives them no power.
    for node_id in [35720, 11861, 7258] {
        assert_eq!(entry(&result, node_id), None);
    }
    Ok(())
}

#[test]
fn every_depth_measures_the_cluster_notables() -> TestResult {
    let Some(state) = build(Game::Poe1, "pobbin_TTIp6NA6Vt5U")? else {
        return Ok(());
    };
    let result = state
        .node_power_snapshot()?
        .compute(&request("Life", Some(1)), &CancelToken::new())?;
    // Upstream lists 308 "Cluster" rows: one for each name of 309 nodes.
    assert_eq!(result.clusters.len(), 308);
    let fettle = result
        .clusters
        .iter()
        .find(|row| row.name == "Fettle")
        .ok_or("no Fettle row")?;
    assert_eq!((fettle.node_id, fettle.power_text.as_str()), (52844, "206"));
    // The cluster templates are not tree nodes of the report.
    assert_eq!(entry(&result, 52844), None);
    Ok(())
}
