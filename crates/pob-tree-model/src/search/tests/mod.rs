//! Tests of the tree search.

mod context;

use pob_core::Game;
use pob_core::tree_annotations::TimelessNodeAnnotation;
use rustc_hash::FxHashMap;

use super::{MatchStep, SearchContext, SearchQuery, step_match};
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
    SearchQuery::parse(query).matching_nodes(&tree, &build.context())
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
fn reads_quoted_phrases_as_text_also_with_pattern_characters() {
    let mut nodes = three();
    nodes.push(normal(
        4,
        "Bracketed",
        &["[Life] 10% increased Attack Speed"],
    ));
    check(&nodes, &[(r#"Life "[" "10%" "Attack Speed""#, &[4])]);
}

#[test]
fn needs_every_word_of_one_alternative() {
    check(
        &three(),
        &[
            ("HEART", &[1]),
            ("fire damage", &[2]),
            ("evasion rating", &[3]),
            ("life regenerate", &[1]),
            ("fire armour", &[]),
            ("walker, reflexes", &[2, 3]),
            ("walker,, ", &[2]),
            ("", &[]),
            ("  , ", &[]),
        ],
    );
}

#[test]
fn matches_by_negation_pattern_and_field() {
    let long = format!("/{}/", "o".repeat(129));
    check(
        &three(),
        &[
            ("-fire", &[1, 3]),
            ("!fire -life", &[3]),
            ("damage -walker, armour", &[3]),
            ("-", &[]),
            (r"/^\d+% increased/", &[2]),
            ("/heart|iron/", &[1, 3]),
            ("/of oak/", &[1]),
            ("-/life/", &[2, 3]),
            ("/[/", &[]),
            ("name:fire", &[2]),
            ("stat:walker", &[]),
            ("stat:/^converts/", &[3]),
            ("NAME:heart -stat:armour", &[1]),
            ("name: fire", &[2]),
            ("/heart/i", &[1]),
            ("/HEART/gi, /walker/m", &[1, 2]),
            ("name:/fire/i", &[2]),
            ("-/life/i", &[2, 3]),
            ("/heart/k", &[]),
            (r"/\d+\%/", &[1, 2]),
            (&long, &[]),
        ],
    );
}

#[test]
fn matches_a_bad_pattern_or_text_after_the_closing_slash_as_text() {
    let nodes = [
        normal(4, "Odd [ Name", &[]),
        normal(5, "Path /a/b", &[]),
        normal(6, "Path a", &[]),
    ];
    check(&nodes, &[("/[/", &[4]), ("/a/b", &[5])]);
}

#[test]
fn reads_upper_case_m_and_s_flags_as_lower_case() {
    let nodes = [normal(1, "Alpha\nBeta", &[])];
    check(
        &nodes,
        &[
            ("/^beta/", &[]),
            ("/^beta/m", &[1]),
            ("/^beta/M", &[1]),
            ("/alpha.beta/", &[]),
            ("/alpha.beta/s", &[1]),
            ("/alpha.beta/S", &[1]),
        ],
    );
}

#[test]
fn reads_nested_quantifier_patterns_as_text_and_keeps_safe_repeated_groups() {
    let nodes = [
        normal(1, "Repeated", &["+20 to maximum life and +15% to fire!"]),
        normal(2, "Literal (a+)+", &[]),
        normal(3, "FireFire", &[]),
    ];
    check(
        &nodes,
        &[
            ("/([a-z ]+)+$/", &[]),
            ("/(a+)+/", &[2]),
            ("/(a*)+/", &[]),
            ("/(a+){2,}/", &[]),
            ("/((a+))+/", &[]),
            ("/(?:fire)+/", &[1, 3]),
            ("/(fire){2}/", &[3]),
        ],
    );
}

#[test]
fn matches_patterns_that_look_around_or_refer_back() {
    let nodes = [
        normal(1, "Minion Damage", &["Minions deal 10% increased Damage"]),
        normal(2, "Fire Damage", &["10% increased Fire Damage"]),
        normal(3, "Spell Echo", &["10% more Spell Damage"]),
    ];
    check(
        &nodes,
        &[
            ("/^(?!.*minion).*damage/", &[2, 3]),
            ("/(?<=fire )damage/", &[2]),
            ("/increased(?= fire)/", &[2]),
            (r"/(l)\1/", &[3]),
        ],
    );
}

#[test]
fn matches_exact_phrases_and_negated_phrases() {
    let nodes = [
        normal(
            1,
            "Heart of Oak",
            &["+10% to maximum Life", "Regenerate 1% of Life per second"],
        ),
        normal(2, "Split Words", &["+10% to maximum Armour", "+20 to Life"]),
        normal(3, "Fire Walker", &["30% increased Fire Damage"]),
    ];
    check(
        &nodes,
        &[
            (r#""maximum life""#, &[1]),
            (r#"-"maximum life" life"#, &[2]),
            (r#"name:"heart of oak", stat:"fire damage""#, &[1, 3]),
            (r#""""#, &[]),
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
