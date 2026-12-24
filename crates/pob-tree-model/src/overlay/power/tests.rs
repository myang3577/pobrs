//! Tests of the node colors of the power heatmap.

use pob_build::{NodePowerEntry, NodePowerRequest, NodePowerResult, PowerMetric};
use pob_core::Game;

use super::{NO_GAIN, PowerHeatmap};
use crate::color::Rgba;
use crate::layout::{GraphNode, NodeStyle, TreeGraph};
use crate::test_support;

const OFFENSE: Rgba = Rgba::rgb(230, 159, 0);
const DEFENSE: Rgba = Rgba::rgb(86, 180, 233);
const BOTH: Rgba = Rgba::rgb(255, 255, 244);

/// Nodes 1 to 5 of the main tree and node 6 of an ascendancy.
fn tree() -> TreeGraph {
    let mut nodes: Vec<GraphNode> = (1..=6)
        .map(|id| test_support::node(id, NodeStyle::Notable, f64::from(id) * 100.0, 0.0))
        .collect();
    nodes[5].ascendancy_name = Some("Juggernaut".to_owned());
    test_support::graph(Game::Poe1, nodes, &[])
}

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

fn dual(node_id: u32, offense: f64, defense: f64) -> NodePowerEntry {
    NodePowerEntry {
        defense: Some(defense),
        ..entry(node_id, offense)
    }
}

fn heatmap(metric: PowerMetric, entries: Vec<NodePowerEntry>) -> PowerHeatmap {
    let result = NodePowerResult {
        request: NodePowerRequest {
            metric,
            max_depth: None,
            weapon_set: 0,
        },
        lower_is_better: false,
        base: None,
        entries,
        clusters: Vec::new(),
    };
    PowerHeatmap::new(&result, &tree())
}

fn life(entries: Vec<NodePowerEntry>) -> PowerHeatmap {
    heatmap(PowerMetric::Stat("Life".to_owned()), entries)
}

#[test]
fn only_the_best_node_has_the_full_brightness() {
    let map = life(vec![
        entry(1, 100.0),
        entry(2, 99.0),
        entry(3, 25.0),
        entry(4, 0.0001),
    ]);
    assert_eq!(map.color(1), DEFENSE);
    let blues: Vec<f32> = (1..=5).map(|id| map.color(id).b).collect();
    assert!(blues.is_sorted_by(|a, b| a > b), "{blues:?}");
    // A quarter of the largest gain has half its brightness.
    assert_eq!(map.color(3), Rgba::rgb(43, 90, 117));
}

#[test]
fn draws_black_the_nodes_without_a_gain() {
    let map = life(vec![entry(1, 10.0), entry(2, 0.0), entry(3, -50.0)]);
    assert_eq!([2, 3, 4].map(|id| map.color(id)), [NO_GAIN; 3]);
    // A loss does not change the scale.
    assert_eq!(map.color(1), DEFENSE);
    let map = life(vec![entry(1, f64::NAN), entry(2, f64::INFINITY)]);
    assert_eq!([1, 2].map(|id| map.color(id)), [NO_GAIN; 2]);
}

#[test]
fn scales_to_the_reachable_unallocated_nodes_of_the_main_tree() {
    let map = life(vec![
        entry(1, 10.0),
        NodePowerEntry {
            allocated: true,
            ..entry(2, 500.0)
        },
        NodePowerEntry {
            points: None,
            ..entry(3, 500.0)
        },
        entry(6, 500.0),
    ]);
    assert_eq!([1, 3, 6].map(|id| map.color(id)), [DEFENSE; 3]);
    assert_eq!(map.color(2), NO_GAIN);
}

#[test]
fn shows_the_best_effect_of_a_mastery() {
    let map = life(vec![entry(1, 5.0), entry(1, 20.0), entry(1, -3.0)]);
    assert_eq!(map.color(1), DEFENSE);
}

#[test]
fn blends_orange_for_offense_blue_for_defense_and_a_light_color_for_both() {
    let map = heatmap(
        PowerMetric::OffenseDefense,
        vec![
            dual(1, 0.2, 0.0),
            dual(2, 0.0, 0.4),
            dual(3, 0.2, 0.4),
            dual(4, -0.05, 0.0),
            dual(5, 0.05, 0.0),
        ],
    );
    let colors = [1, 2, 3, 4].map(|id| map.color(id));
    assert_eq!(colors, [OFFENSE, DEFENSE, BOTH, NO_GAIN]);
    assert_eq!(map.color(5), Rgba::rgb(115, 80, 0));
}
