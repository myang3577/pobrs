//! Tests of the ascendancy of the build in the center of the tree.

use std::error::Error;

use pob_core::Game;
use pob_data_gen::tree::PassiveTreeData;
use serde_json::{Value, json};

use super::CenterAscendancy;
use crate::camera::Camera;
use crate::color::Rgba;
use crate::draw::{DrawItem, DrawList, Segment, flavour_texts};
use crate::geometry::{Point, Size};
use crate::hit_test::HitQuery;
use crate::layout::TreeGraph;
use crate::radii::NodeRadii;
use crate::scene::{BuildMarks, NodeSet, PointerMarks};
use crate::test_support::scene;

type TestResult = Result<(), Box<dyn Error>>;

/// A Witch tree with the Lich at X 5000: its start 1 and its notable 2, 100 to the right. The
/// Abyssal Lich uses the nodes of the Lich. Node 3 is a node of the main tree at X 300.
fn lich_graph(game: Game) -> Result<TreeGraph, Box<dyn Error>> {
    let background =
        |x: f64| json!({"x": x, "y": 0.0, "width": 1500.0, "height": 1500.0, "image": "Classes"});
    let node = |id: u32, kind: &str, ascendancy: Option<&str>, links: &[u32]| {
        json!({
            "id": id, "name": format!("n{id}"), "kind": kind, "ascendancy_name": ascendancy,
            "group_id": id, "orbit": 0, "orbit_index": 0, "out_edges": links, "in_edges": [],
            "stats": [], "grant_passive_points": 0, "mastery_effect_ids": [],
            "unlock_nodes": [], "free_allocate": false,
        })
    };
    let groups: Vec<Value> = [(1, 5000.0), (2, 5100.0), (3, 300.0)]
        .iter()
        .map(|(id, x)| json!({"id": id, "x": x, "y": 0.0, "orbits": [0], "nodes": [id]}))
        .collect();
    let mut class = json!({
        "id": 1, "name": "Witch", "base_str": 0, "base_dex": 0, "base_int": 0, "start_node": null,
        "ascendancies": [
            {"id": "Lich", "name": "Lich"},
            {"id": "Abyssal Lich", "name": "Abyssal Lich", "node_ascendancy": "Lich"},
        ],
    });
    if game == Game::Poe2 {
        class["background"] = background(0.0);
        for index in 0..2 {
            class["ascendancies"][index]["background"] = background(5000.0);
        }
        class["ascendancies"][0]["flavour"] = json!({"text": "Rule the dead.", "color": [255, 0, 51], "x": 100, "y": -600, "width": 560});
    }
    let data: PassiveTreeData = serde_json::from_value(json!({
        "game": game, "tree_version": "test", "upstream_commit": "test", "classes": [class],
        "groups": groups, "mastery_effects": {},
        "nodes": [
            node(1, "ascendancy_start", Some("Lich"), &[2]),
            node(2, "notable", Some("Lich"), &[]),
            node(3, "normal", None, &[]),
        ],
    }))?;
    Ok(TreeGraph::from_tree(&data))
}

fn build(ascendancy: Option<&str>, allocated: &[u32]) -> BuildMarks {
    BuildMarks {
        ascendancy_name: ascendancy.map(str::to_owned),
        allocated: allocated.iter().copied().collect(),
        ..BuildMarks::default()
    }
}

#[test]
fn the_center_has_the_nodes_of_the_ascendancy_of_the_build() -> TestResult {
    let graph = lich_graph(Game::Poe2)?;
    let lich = Some(CenterAscendancy {
        nodes: [1, 2].into_iter().collect(),
        offset: Point::new(-5000.0, 0.0),
    });
    let of =
        |ascendancy, allocated: &[u32]| CenterAscendancy::of(&graph, &build(ascendancy, allocated));
    assert_eq!(of(Some("Lich"), &[]), lich);
    assert_eq!(of(Some("Abyssal Lich"), &[]), lich);
    assert_eq!(of(None, &[1]), lich);
    assert_eq!(of(Some("None"), &[3]), None);
    let poe1 = lich_graph(Game::Poe1)?;
    assert_eq!(
        CenterAscendancy::of(&poe1, &build(Some("Lich"), &[1])),
        None
    );
    Ok(())
}

/// The center X of the circles and the ends of the lines that `items` draw in the view.
fn drawn_x(items: &[DrawItem]) -> (Vec<f64>, Vec<(f64, f64)>) {
    let (mut circles, mut lines) = (Vec::new(), Vec::new());
    for item in items {
        let DrawItem::Stroke(stroke) = item else {
            continue;
        };
        for segment in &stroke.segments {
            match segment {
                Segment::Circle { center, .. } => circles.push(center.x),
                Segment::Line { from, to } => lines.push((from.x, to.x)),
                Segment::Arc { .. } => {}
            }
        }
    }
    (circles, lines)
}

#[test]
fn the_ascendancy_draws_in_the_center_with_its_edges_and_marks() -> TestResult {
    let graph = lich_graph(Game::Poe2)?;
    let marks = BuildMarks {
        matches: vec![2, 3],
        ..build(Some("Lich"), &[])
    };
    let pointer = PointerMarks::default();
    let (_, lines) = drawn_x(&DrawList::base(&scene(&graph, None, &marks, &pointer)).items);
    assert_eq!(lines, [(0.0, 100.0)]);
    // The view shows X 0 to 800: node 3 at its place, and the copy of node 2.
    let (matches, _) = drawn_x(&DrawList::overlay(&scene(&graph, None, &marks, &pointer)).items);
    assert_eq!(matches, [300.0, 100.0]);
    let unascended = BuildMarks {
        ascendancy_name: None,
        ..marks
    };
    let drawn = scene(&graph, None, &unascended, &pointer);
    assert_eq!(drawn_x(&DrawList::overlay(&drawn).items).0, [300.0]);
    Ok(())
}

#[test]
fn the_pointer_finds_the_nodes_at_both_places() -> TestResult {
    let graph = lich_graph(Game::Poe2)?;
    let marks = build(Some("Lich"), &[]);
    let center = CenterAscendancy::of(&graph, &marks);
    let none = NodeSet::default();
    let node_at = |x: f64, center: Option<&CenterAscendancy>| {
        let query = HitQuery {
            camera: Camera {
                scale: 1.0,
                offset: Point::default(),
            },
            point: Point::new(x, 0.0),
            radii: NodeRadii::PLAIN,
            skip_class_starts: false,
            locked: &none,
            allocated: &none,
            center,
        };
        graph.node_at(&query).map(|node| node.id)
    };
    assert_eq!(node_at(5100.0, center.as_ref()), Some(2));
    assert_eq!(node_at(100.0, center.as_ref()), Some(2));
    assert_eq!(node_at(300.0, center.as_ref()), Some(3));
    // Only the ascendancy has a copy: node 3 has none at its distance from the center.
    assert_eq!(node_at(-4700.0, center.as_ref()), None);
    assert_eq!(node_at(100.0, None), None);
    Ok(())
}

#[test]
fn the_flavour_text_shows_on_the_art_at_both_places() -> TestResult {
    let graph = lich_graph(Game::Poe2)?;
    let texts = |ascendancy, scale: f64| {
        let camera = Camera {
            scale,
            offset: Point::new(0.0, 1500.0 * scale),
        };
        let view = Size::new(6000.0, 4000.0);
        flavour_texts(&graph, &build(ascendancy, &[]), (camera, view))
            .iter()
            .map(|text| (text.center, text.color))
            .collect::<Vec<_>>()
    };
    let red = Rgba::rgb(255, 0, 51);
    // The text is above the center of the art, whose drawn size is twice its size in the data.
    let (center, place) = (Point::new(200.0, 300.0), Point::new(5200.0, 300.0));
    assert_eq!(texts(Some("Lich"), 1.0), [(center, red), (place, red)]);
    let dark = Rgba {
        r: 0.5,
        g: 0.0,
        b: 0.1,
        a: 1.0,
    };
    assert_eq!(texts(None, 1.0), [(place, dark)]);
    // A text that is too small to read does not show.
    assert_eq!(texts(Some("Lich"), 0.1), []);
    Ok(())
}
