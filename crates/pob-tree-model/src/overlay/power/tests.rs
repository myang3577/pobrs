//! Tests of the ring colors of the power heatmap.

use pob_build::{NodePowerEntry, NodePowerRequest, NodePowerResult, PowerMetric};

use super::{
    NEUTRAL, dual_power_color, dual_power_colors, heatmap_colors, power_color, power_colors,
};
use crate::color::Rgba;

const OFFENSE: Rgba = Rgba::rgb(230, 159, 0);
const DEFENSE: Rgba = Rgba::rgb(86, 180, 233);
const BOTH: Rgba = Rgba::rgb(255, 255, 244);

fn entry(node_id: u32, power: f64) -> NodePowerEntry {
    NodePowerEntry {
        node_id,
        mastery_effect: None,
        allocated: false,
        power,
        defense: None,
        points: Some(1),
        per_point: power,
        power_text: String::new(),
        per_point_text: String::new(),
    }
}

fn result(metric: PowerMetric, entries: Vec<NodePowerEntry>) -> NodePowerResult {
    NodePowerResult {
        request: NodePowerRequest {
            metric,
            max_depth: None,
            weapon_set: 0,
        },
        lower_is_better: false,
        entries,
        clusters: Vec::new(),
    }
}

#[test]
fn uses_a_symmetric_diverging_scale_with_a_neutral_zero() {
    let scale: Vec<_> = [-10.0, -1.0, 0.0, 1.0, 10.0]
        .into_iter()
        .map(|delta| power_color(delta, 10.0))
        .collect();
    let expected = [
        Some(Rgba::rgb(230, 159, 0)),
        Some(Rgba::rgb(203, 177, 118)),
        Some(NEUTRAL),
        Some(Rgba::rgb(143, 186, 214)),
        Some(Rgba::rgb(86, 180, 233)),
    ];
    assert_eq!(scale, expected);
}

#[test]
fn gives_no_color_to_unavailable_deltas() {
    assert_eq!(power_color(f64::NAN, 10.0), None);
    assert_eq!(power_color(f64::INFINITY, 10.0), None);
    let colors = power_colors(&[(1, 5.0), (2, f64::NAN)]);
    let ids: Vec<u32> = colors.iter().map(|&(id, _)| id).collect();
    assert_eq!(ids, [1]);
}

#[test]
fn scales_the_unallocated_nodes_and_shows_the_best_mastery_effect() {
    let mut entries = vec![
        entry(1, 20.0),
        entry(2, -6.0),
        entry(3, 5.0),
        entry(3, 10.0),
    ];
    entries.push(NodePowerEntry {
        allocated: true,
        ..entry(4, -50.0)
    });
    let colors = heatmap_colors(&result(PowerMetric::Stat("Life".to_owned()), entries));
    let expected: Vec<_> = [(1, 20.0), (2, -6.0), (3, 10.0)]
        .into_iter()
        .filter_map(|(id, delta)| Some((id, power_color(delta, 20.0)?)))
        .collect();
    assert_eq!(colors, expected);
    let empty = result(PowerMetric::Stat("Life".to_owned()), Vec::new());
    assert_eq!(heatmap_colors(&empty), []);
}

#[test]
fn blends_orange_for_offense_blue_for_defense_and_a_light_color_for_both() {
    let max = (100.0, 100.0);
    assert_eq!(dual_power_color(100.0, 0.0, max), Some(OFFENSE));
    assert_eq!(dual_power_color(0.0, 100.0, max), Some(DEFENSE));
    assert_eq!(dual_power_color(100.0, 100.0, max), Some(BOTH));
    assert_eq!(dual_power_color(0.0, 0.0, max), None);
    assert_eq!(dual_power_color(f64::NAN, 50.0, max), None);
}

#[test]
fn blends_the_offense_and_defense_of_each_node() {
    let with_defense = |id: u32, power: f64, defense: f64| NodePowerEntry {
        defense: Some(defense),
        ..entry(id, power)
    };
    let entries = vec![
        with_defense(1, 0.2, 0.0),
        with_defense(2, 0.1, 0.4),
        with_defense(3, 0.0, 0.4),
        with_defense(4, -0.05, 0.0),
    ];
    let colors = heatmap_colors(&result(PowerMetric::OffenseDefense, entries));
    let mixed = dual_power_color(0.1, 0.4, (0.2, 0.4));
    let expected: Vec<_> = [(1, Some(OFFENSE)), (2, mixed), (3, Some(DEFENSE))]
        .into_iter()
        .filter_map(|(id, color)| Some((id, color?)))
        .collect();
    assert_eq!(colors, expected);
    assert_eq!(dual_power_colors(&[], &[]), []);
}
