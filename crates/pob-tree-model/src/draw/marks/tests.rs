//! Tests of the marks of the build, the search, and the power report.

use std::error::Error;

use pob_core::Game;
use pob_core::tree_annotations::{
    AnointedNode, ClassStartPath, JewelRadiusHighlight, PassiveTreeAnnotations,
    TimelessNodeAnnotation,
};
use rustc_hash::FxHashSet;

use super::{
    push_annotations, push_ascendancy_labels, push_matches, push_power_focus, push_power_rings,
};
use crate::color::Rgba;
use crate::draw::frame::Frame;
use crate::draw::items::{DrawItem, Fill, Glow, Shape, TextLabel};
use crate::draw::palette::{MATCH, MATCH_CURRENT};
use crate::draw::test_items::{camera, circles_in, line_with_locked_end, run, strokes};
use crate::geometry::Point;
use crate::layout::{GraphNode, NodeStyle, TreeGraph};
use crate::overlay::{AnnotationIndex, ascendancy_labels};
use crate::scene::{BuildMarks, PointerMarks};
use crate::test_support::{graph, node, scene};

type TestResult = Result<(), Box<dyn Error>>;
type Pass = fn(&mut Vec<DrawItem>, &Frame<'_>);

const ANOINTED: Rgba = Rgba::rgb(0xff, 0x9f, 0x1c);
const INSTILLED: Rgba = Rgba::rgb(0x2e, 0xc4, 0xb6);
const CLASS_START_PATH: Rgba = Rgba::rgb(0xff, 0xd6, 0x2a);
const RADIUS_NODE: Rgba = Rgba::from_rgba8(232, 184, 74, 0.9);
const TIMELESS: Rgba = Rgba::rgb(0xa5, 0x5e, 0xea);
const FOCUS: Rgba = Rgba::rgb(0xff, 0x4f, 0xd8);

/// The items of `pass` on `graph`, at `scale` with the tree origin at `offset`.
fn draw(
    graph: &TreeGraph,
    (build, hover): (&BuildMarks, Option<u32>),
    (scale, offset): (f64, (f64, f64)),
    pass: Pass,
) -> Vec<DrawItem> {
    let pointer = PointerMarks {
        hover,
        ..PointerMarks::default()
    };
    let mut drawn = scene(graph, None, build, &pointer);
    drawn.camera = camera(scale, offset);
    run(&drawn, pass)
}

/// A socket, a notable, and a normal node, 1000 tree units apart on the X axis.
fn annotated_tree(game: Game) -> TreeGraph {
    let kinds = [NodeStyle::Socket, NodeStyle::Notable, NodeStyle::Normal];
    let nodes = (1..)
        .zip(kinds)
        .map(|(id, kind)| node(id, kind, f64::from(id) * 1000.0, 0.0))
        .collect();
    graph(game, nodes, &[])
}

fn annotations() -> AnnotationIndex {
    AnnotationIndex::new(&PassiveTreeAnnotations {
        anointed_nodes: vec![AnointedNode {
            node_id: 2,
            name: "Node 2".to_owned(),
            source: "Glyph Charm".to_owned(),
        }],
        timeless_nodes: vec![TimelessNodeAnnotation {
            node_id: 3,
            original_name: "Node 3".to_owned(),
            display_name: "Ritual of Might".to_owned(),
            stats: vec!["+20 to Strength".to_owned()],
            replaced: true,
            jewel_name: "Lethal Pride".to_owned(),
        }],
        jewel_radii: vec![JewelRadiusHighlight {
            socket_id: 1,
            item_name: "Ring Eye".to_owned(),
            inner_radius: 0.0,
            outer_radius: 960.0,
            increased: false,
            affected_nodes: vec![3],
        }],
        class_start_paths: vec![
            ClassStartPath {
                socket_id: 1,
                distance: 1,
                scales_jewel: true,
                nodes: vec![1, 2, 3],
            },
            ClassStartPath {
                socket_id: 8,
                distance: 4,
                scales_jewel: false,
                nodes: vec![8, 9],
            },
        ],
        threshold_sockets: Vec::new(),
        unconnected_nodes: Vec::new(),
        radius_attributes: Vec::new(),
    })
}

/// The annotations of the annotated tree at scale 0.1, with the tree origin at (100, 300).
fn annotated(game: Game, hover: Option<u32>) -> Vec<DrawItem> {
    let build = BuildMarks {
        annotations: annotations(),
        ..BuildMarks::default()
    };
    draw(
        &annotated_tree(game),
        (&build, hover),
        (0.1, (100.0, 300.0)),
        push_annotations,
    )
}

/// The center X of the rings in `color`, in ascending order.
fn ring_xs(items: &[DrawItem], color: Rgba) -> Vec<f64> {
    let mut xs: Vec<f64> = circles_in(items, color).iter().map(|ring| ring.0).collect();
    xs.sort_by(f64::total_cmp);
    xs
}

#[test]
fn marks_the_nodes_that_items_allocate_by_game() {
    // Node 2 is at 100 + 2000 * 0.1 = 300 pixels.
    let poe1 = annotated(Game::Poe1, None);
    assert_eq!(ring_xs(&poe1, ANOINTED), [300.0]);
    assert_eq!(ring_xs(&poe1, INSTILLED), Vec::<f64>::new());
    let halo = strokes(&poe1)
        .into_iter()
        .find(|stroke| stroke.color == ANOINTED);
    let glow = Glow {
        color: ANOINTED,
        blur: 8.0,
    };
    assert_eq!(halo.and_then(|stroke| stroke.glow), Some(glow));
    assert_eq!(ring_xs(&annotated(Game::Poe2, None), INSTILLED), [300.0]);
}

#[test]
fn rings_the_split_personality_path_and_marks_timeless_nodes() {
    let items = annotated(Game::Poe1, None);
    assert_eq!(ring_xs(&items, CLASS_START_PATH), [200.0, 300.0, 400.0]);
    assert_eq!(ring_xs(&items, TIMELESS), [400.0]);
    let timeless = strokes(&items)
        .into_iter()
        .find(|stroke| stroke.color == TIMELESS);
    assert_eq!(
        timeless.map(|stroke| stroke.dash.clone()),
        Some(vec![3.0, 3.0])
    );
    let badge = items.iter().any(|item| {
        matches!(item, DrawItem::Fill(Fill { shape: Shape::Circle { radius, .. }, .. }) if (*radius - 3.0).abs() < 1e-9)
    });
    assert!(badge);
}

#[test]
fn outlines_the_nodes_in_the_radius_of_the_hovered_socket_only() {
    assert_eq!(
        ring_xs(&annotated(Game::Poe1, None), RADIUS_NODE),
        Vec::<f64>::new()
    );
    assert_eq!(
        ring_xs(&annotated(Game::Poe1, Some(1)), RADIUS_NODE),
        [400.0]
    );
    assert_eq!(
        ring_xs(&annotated(Game::Poe1, Some(2)), RADIUS_NODE),
        Vec::<f64>::new()
    );
    let empty = draw(
        &annotated_tree(Game::Poe1),
        (&BuildMarks::default(), Some(1)),
        (0.1, (100.0, 300.0)),
        push_annotations,
    );
    assert_eq!(empty, []);
}

/// Two notables at X 50 and 100.
fn power_tree() -> TreeGraph {
    let nodes = vec![
        node(1, NodeStyle::Notable, 50.0, 0.0),
        node(2, NodeStyle::Notable, 100.0, 0.0),
    ];
    graph(Game::Poe1, nodes, &[])
}

#[test]
fn rings_each_unallocated_power_candidate() {
    let colors = [Rgba::rgb(1, 2, 3), Rgba::rgb(4, 5, 6), Rgba::rgb(7, 8, 9)];
    let build = BuildMarks {
        allocated: [2].into_iter().collect(),
        power: (1..).zip(colors).collect(),
        ..BuildMarks::default()
    };
    let items = draw(
        &power_tree(),
        (&build, None),
        (1.0, (0.0, 100.0)),
        push_power_rings,
    );
    let drawn: Vec<(Rgba, f64)> = strokes(&items)
        .iter()
        .map(|stroke| (stroke.color, stroke.width))
        .collect();
    assert_eq!(drawn, [(Rgba::rgb(1, 2, 3), 3.0)]);
}

#[test]
fn draws_the_focus_ring_of_a_known_focused_node_on_the_pointer_layer() -> TestResult {
    let tree = power_tree();
    let focus = |focused: Option<u32>| {
        let build = BuildMarks {
            focused,
            ..BuildMarks::default()
        };
        draw(&tree, (&build, None), (1.0, (0.0, 100.0)), push_power_focus)
    };
    let items = focus(Some(2));
    let [stroke] = strokes(&items)[..] else {
        return Err("expected one ring".into());
    };
    assert_eq!(stroke.color, FOCUS);
    assert_eq!(stroke.glow.map(|glow| glow.color), Some(FOCUS));
    // The radius is the notable radius plus 14 pixels.
    assert_eq!(circles_in(&items, FOCUS), [(100.0, 30.0 + 14.0)]);
    assert_eq!(focus(Some(9)), []);
    assert_eq!(focus(None), []);
    let build = BuildMarks {
        focused: Some(2),
        ..BuildMarks::default()
    };
    let pointer = PointerMarks::default();
    let base = scene(&tree, None, &build, &pointer);
    let mut items = Vec::new();
    push_power_focus(&mut items, &Frame::new(&base, false));
    assert_eq!(items, []);
    Ok(())
}

#[test]
fn rings_the_shown_search_matches_and_the_current_match_twice() {
    let tree = line_with_locked_end(NodeStyle::Notable, &[]);
    let build = BuildMarks {
        matches: vec![1, 2, 3],
        current_match: Some(2),
        ..BuildMarks::default()
    };
    let items = draw(&tree, (&build, None), (0.1, (0.0, 100.0)), push_matches);
    // A normal node of radius 1.8 pixels gets the smallest ring, 7 pixels.
    assert_eq!(circles_in(&items, MATCH), [(0.0, 7.0), (10.0, 7.0)]);
    assert_eq!(circles_in(&items, MATCH_CURRENT), [(10.0, 11.0)]);
    let glow = Glow {
        color: MATCH,
        blur: 10.0,
    };
    assert!(
        strokes(&items)
            .iter()
            .all(|stroke| stroke.glow == Some(glow))
    );
}

#[test]
fn puts_each_ascendancy_name_at_the_centroid_of_its_nodes() {
    let named = |id: u32, name: Option<&str>, (x, y): (f64, f64)| GraphNode {
        ascendancy_name: name.map(str::to_owned),
        ..node(id, NodeStyle::Normal, x, y)
    };
    let nodes = vec![
        named(1, Some("Juggernaut"), (100.0, 200.0)),
        named(2, Some("Juggernaut"), (300.0, 400.0)),
        named(3, Some("Berserker"), (-50.0, 0.0)),
        named(4, None, (0.0, 0.0)),
    ];
    let tree = graph(Game::Poe1, nodes, &[]);
    let build = BuildMarks::default();
    let items = draw(
        &tree,
        (&build, None),
        (1.0, (400.0, 300.0)),
        push_ascendancy_labels,
    );
    let labels: Vec<(&str, Point)> = items
        .iter()
        .filter_map(|item| match item {
            DrawItem::Text(TextLabel { text, center, .. }) => Some((text.as_str(), *center)),
            _ => None,
        })
        .collect();
    let expected = [
        ("Juggernaut", Point::new(600.0, 600.0)),
        ("Berserker", Point::new(350.0, 300.0)),
    ];
    assert_eq!(labels, expected);
    let unreadable = draw(
        &tree,
        (&build, None),
        (0.05, (400.0, 300.0)),
        push_ascendancy_labels,
    );
    assert_eq!(unreadable, []);
}

#[test]
fn keeps_the_shorter_of_two_overlapping_names_or_the_active_one() {
    let named = |id: u32, name: &str, (x, y): (f64, f64)| GraphNode {
        ascendancy_name: Some(name.to_owned()),
        ..node(id, NodeStyle::Normal, x, y)
    };
    let nodes = vec![
        named(1, "Abyssal Lich", (1000.0, 1000.0)),
        named(2, "Lich", (1010.0, 990.0)),
        named(3, "Berserker", (-50.0, 0.0)),
    ];
    let tree = graph(Game::Poe2, nodes, &[]);
    let kept = |active: &[&str]| -> Vec<String> {
        let active: FxHashSet<&str> = active.iter().copied().collect();
        ascendancy_labels(&tree, &active)
            .iter()
            .map(|label| label.name.to_owned())
            .collect()
    };
    assert_eq!(kept(&[]), ["Lich", "Berserker"]);
    assert_eq!(kept(&["Abyssal Lich"]), ["Abyssal Lich", "Berserker"]);
    let build = BuildMarks {
        allocated: [1, 3].into_iter().collect(),
        ..BuildMarks::default()
    };
    let pointer = PointerMarks::default();
    let shown = scene(&tree, None, &build, &pointer);
    let active = Frame::new(&shown, true).active_ascendancies();
    let expected: FxHashSet<&str> = ["Abyssal Lich", "Berserker"].into_iter().collect();
    assert_eq!(active, expected);
}
