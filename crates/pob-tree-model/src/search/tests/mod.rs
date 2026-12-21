//! Tests of the tree search.

mod context;

use pob_core::Game;
use pob_core::tree_annotations::TimelessNodeAnnotation;
use rustc_hash::FxHashMap;

use pob_format::search::SearchQuery;

use super::{MatchStep, SYNTAX, SearchContext, matching_nodes, step_match};
use crate::layout::{GraphNode, NodeStyle};
use crate::scene::NodeSet;
use crate::test_support::{graph, node};

/// The state of a build that the search reads.
#[derive(Default)]
struct Build {
    allocated: NodeSet,
    timeless: FxHashMap<u32, TimelessNodeAnnotation>,
    cluster_sockets: NodeSet,
    locked: NodeSet,
}

impl Build {
    fn context(&self) -> SearchContext<'_> {
        SearchContext {
            allocated: &self.allocated,
            timeless: &self.timeless,
            cluster_sockets: &self.cluster_sockets,
            locked: &self.locked,
        }
    }
}

fn named(id: u32, kind: NodeStyle, name: &str, stats: &[&str]) -> GraphNode {
    GraphNode {
        name: name.to_owned(),
        stats: stats.iter().map(|&line| line.to_owned()).collect(),
        ..node(id, kind, f64::from(id) * 100.0, f64::from(id) * 50.0)
    }
}

fn normal(id: u32, name: &str, stats: &[&str]) -> GraphNode {
    named(id, NodeStyle::Normal, name, stats)
}

fn search(nodes: &[GraphNode], query: &str, build: &Build) -> Vec<u32> {
    let tree = graph(Game::Poe1, nodes.to_vec(), &[]);
    matching_nodes(
        &SearchQuery::parse_with(query, &SYNTAX),
        &tree,
        &build.context(),
    )
}

/// The ids of the nodes that match each query.
fn each(nodes: &[GraphNode], queries: &[&str]) -> Vec<Vec<u32>> {
    let build = Build::default();
    queries
        .iter()
        .map(|query| search(nodes, query, &build))
        .collect()
}

fn three() -> Vec<GraphNode> {
    vec![
        normal(
            1,
            "Heart of Oak",
            &["+10% to maximum Life", "Regenerate 1% of Life per second"],
        ),
        normal(2, "Fire Walker", &["30% increased Fire Damage"]),
        normal(
            3,
            "Iron Reflexes",
            &["Converts all Evasion Rating to Armour"],
        ),
    ]
}

/// Checks the matches of `(query, ids)` cases in `nodes`.
fn check(nodes: &[GraphNode], cases: &[(&str, &[u32])]) {
    let queries: Vec<_> = cases.iter().map(|(query, _)| *query).collect();
    let expected: Vec<Vec<u32>> = cases.iter().map(|(_, ids)| ids.to_vec()).collect();
    assert_eq!(each(nodes, &queries), expected, "{queries:?}");
}

#[test]
fn matches_names_and_stats_by_field_and_alternative() {
    check(
        &three(),
        &[
            ("walker, reflexes", &[2, 3]),
            ("(fire|evasion) -walker", &[3]),
            ("", &[]),
            ("name:fire", &[2]),
            ("stat:walker", &[]),
            ("stat:/^converts/", &[3]),
            ("NAME:heart -stat:armour", &[1]),
            ("name:(oak|iron)", &[1, 3]),
        ],
    );
}

#[test]
fn matches_oil_emotion_and_distilled_recipes() {
    let recipe = |id: u32, name: &str, recipe: &[&str]| GraphNode {
        recipe: recipe.iter().map(|&line| line.to_owned()).collect(),
        ..named(id, NodeStyle::Notable, name, &[])
    };
    let nodes = [
        recipe(1, "Whispers of Doom", &["GoldenOil", "GoldenOil"]),
        recipe(2, "Beef", &["SepiaOil", "AmberOil", "AmberOil"]),
        recipe(3, "Honed Instincts", &["Paranoia", "DistilledGreed"]),
        normal(4, "Travel", &[]),
    ];
    check(
        &nodes,
        &[
            ("oil:golden", &[1]),
            (r#"oil:"golden oil""#, &[1]),
            ("oil:sepia oil:amber", &[2]),
            ("emotion:paranoia distilled:greed", &[3]),
            ("-oil:golden is:notable", &[2, 3]),
        ],
    );
}

#[test]
fn steps_through_the_matches_and_wraps_around() {
    let build = Build::default();
    let matches = search(&three(), "e", &build);
    assert_eq!(matches, [1, 2, 3]);
    let mut current = None;
    let mut selected = Vec::new();
    for step in [MatchStep::Previous, MatchStep::Next, MatchStep::Previous] {
        current = step_match(&matches, current, step);
        selected.extend(current);
    }
    assert_eq!(selected, [3, 1, 3]);
    assert_eq!(step_match(&matches, None, MatchStep::Next), Some(1));
    assert_eq!(step_match(&matches, Some(2), MatchStep::Next), Some(3));
    assert_eq!(step_match(&[], None, MatchStep::Next), None);
}

#[test]
fn matches_exact_node_id_without_partial_matches() {
    let nodes = [
        normal(123, "Alpha", &[]),
        normal(1234, "Beta", &[]),
        normal(12345, "Gamma", &[]),
    ];
    check(
        &nodes,
        &[
            ("1234", &[1234]),
            ("123", &[123]),
            ("1234 | 123", &[123, 1234]),
            ("234", &[]),
            ("name:1234", &[]),
            ("stat:1234", &[]),
        ],
    );
}
