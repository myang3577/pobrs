//! Tests of the jewel radius rings of the draw list.

use std::error::Error;

use pob_core::Game;
use serde_json::json;

use super::{PREVIEW_STROKE, RING_FRAME_MS, SOCKETED_STROKE, has_turning_rings, push_jewel_layer};
use crate::art::TreeArt;
use crate::draw::items::{DrawItem, Fill, Shape};
use crate::draw::test_items::{camera, circles_in, run, sprites, strokes};
use crate::geometry::{Point, Size};
use crate::layout::{NodeStyle, TreeGraph};
use crate::overlay::SocketRadius;
use crate::overlay::test_radii::jewel_radii;
use crate::scene::{BuildMarks, PointerMarks};
use crate::test_support::{art, graph, node, scene};

type TestResult = Result<(), Box<dyn Error>>;

const HOVER_SOCKET: u32 = 1;
const JEWELED_SOCKET: u32 = 2;
const OUTER_SOCKET: u32 = 2491;
const CHILD_SOCKET: u32 = 10_532;
const POE1_PREVIEW_PIXELS: [f64; 5] = [96.0, 144.0, 180.0, 240.0, 288.0];

fn sockets(game: Game) -> TreeGraph {
    let socket = |id: u32, x: f64| node(id, NodeStyle::Socket, x, 0.0);
    let nodes = vec![
        socket(HOVER_SOCKET, 1000.0),
        socket(JEWELED_SOCKET, 2000.0),
        socket(OUTER_SOCKET, 4000.0),
        socket(CHILD_SOCKET, 5000.0),
    ];
    graph(game, nodes, &[])
}

fn full(outer: f64) -> SocketRadius {
    SocketRadius {
        inner: 0.0,
        outer,
        increased: false,
    }
}

/// The jewel layer of the sockets at `scale`, with the tree origin at (100, 300).
fn layer(
    game: Game,
    build: &BuildMarks,
    hover: Option<u32>,
    (art, scale): (Option<&TreeArt>, f64),
) -> Vec<DrawItem> {
    let graph = sockets(game);
    let pointer = PointerMarks {
        hover,
        ..PointerMarks::default()
    };
    let mut drawn = scene(&graph, art, build, &pointer);
    drawn.camera = camera(scale, (100.0, 300.0));
    run(&drawn, push_jewel_layer)
}

fn build(game: Game) -> BuildMarks {
    BuildMarks {
        cluster_sockets: [CHILD_SOCKET].into_iter().collect(),
        radius_previews: jewel_radii(game),
        ..BuildMarks::default()
    }
}

/// The plain preview rings of a hover on `socket`, as `(x, radius)`.
fn preview_circles(socket: u32) -> Vec<(f64, f64)> {
    let items = layer(Game::Poe1, &build(Game::Poe1), Some(socket), (None, 0.1));
    circles_in(&items, PREVIEW_STROKE)
}

#[test]
fn draws_every_fixed_ring_of_a_hovered_socket_in_pixels() {
    // The socket is at 100 + 1000 * 0.1 = 200 pixels.
    let expected = POE1_PREVIEW_PIXELS.map(|radius| (200.0, radius));
    assert_eq!(preview_circles(HOVER_SOCKET), expected);
    // The outer cluster socket shows the preview, its mounted child socket none.
    assert_eq!(
        preview_circles(OUTER_SOCKET),
        POE1_PREVIEW_PIXELS.map(|radius| (500.0, radius))
    );
    assert_eq!(preview_circles(CHILD_SOCKET), []);
}

#[test]
fn fills_and_strokes_both_edges_of_a_ring_with_a_hole() {
    let mut marks = build(Game::Poe1);
    let ring = SocketRadius {
        inner: 1320.0,
        ..full(1680.0)
    };
    marks.jewel_radii.push((JEWELED_SOCKET, ring));
    let items = layer(Game::Poe1, &marks, None, (None, 0.1));
    assert_eq!(
        circles_in(&items, SOCKETED_STROKE),
        [(300.0, 168.0), (300.0, 132.0)]
    );
    let annulus = Shape::Annulus {
        center: Point::new(300.0, 300.0),
        inner: 132.0,
        outer: 168.0,
    };
    assert!(matches!(items.first(), Some(DrawItem::Fill(Fill { shape, .. })) if *shape == annulus));
    assert!(
        strokes(&items)
            .iter()
            .all(|stroke| (stroke.width - 1.5).abs() < 1e-9)
    );
}

#[test]
fn draws_no_preview_without_radii_or_hover_and_no_empty_ring() {
    let none = layer(
        Game::Poe1,
        &BuildMarks::default(),
        Some(HOVER_SOCKET),
        (None, 0.1),
    );
    assert_eq!(none, []);
    assert_eq!(layer(Game::Poe1, &build(Game::Poe1), None, (None, 0.1)), []);
    let mut empty = build(Game::Poe1);
    empty.jewel_radii.push((JEWELED_SOCKET, full(0.0)));
    assert_eq!(layer(Game::Poe1, &empty, None, (None, 0.1)), []);
}

#[test]
fn draws_poe2_preview_rings_from_the_radii_of_the_game_data() {
    let items = layer(
        Game::Poe2,
        &build(Game::Poe2),
        Some(HOVER_SOCKET),
        (None, 0.5),
    );
    let expected = [420.0, 483.0, 546.0, 630.0].map(|radius| (600.0, radius));
    assert_eq!(circles_in(&items, PREVIEW_STROKE), expected);
}

fn ring_art(loaded: bool) -> Result<TreeArt, Box<dyn Error>> {
    let images = json!({
        "ShadedOuterRing": "ui/ShadedOuterRing.png",
        "ring": "ui/ring.png",
    });
    let size = if loaded {
        Size::new(98.0, 98.0)
    } else {
        Size::default()
    };
    art(Game::Poe1, &json!({}), &images, size)
}

#[test]
fn draws_art_rings_first_and_the_rings_without_art_plain() -> TestResult {
    let mut marks = build(Game::Poe1);
    marks.jewel_radii.push((HOVER_SOCKET, full(960.0)));
    let art = ring_art(true)?;
    let items = layer(Game::Poe1, &marks, Some(HOVER_SOCKET), (Some(&art), 0.1));
    let paths: Vec<_> = sprites(&items)
        .iter()
        .filter_map(|sprite| art.image_path(sprite.image))
        .collect();
    let mut expected = vec!["ui/ring.png"; 5];
    expected.push("ui/ShadedOuterRing.png");
    assert_eq!(paths, expected);
    assert_eq!(strokes(&items), Vec::<&crate::draw::Stroke>::new());
    let unloaded = ring_art(false)?;
    let plain = layer(
        Game::Poe1,
        &marks,
        Some(HOVER_SOCKET),
        (Some(&unloaded), 0.1),
    );
    assert_eq!(sprites(&plain).len(), 0);
    assert_eq!(circles_in(&plain, SOCKETED_STROKE), [(200.0, 96.0)]);
    Ok(())
}

#[test]
fn turns_while_the_shaded_rings_of_a_socketed_jewel_show() -> TestResult {
    let nodes = vec![
        node(1, NodeStyle::Socket, 0.0, 0.0),
        node(2, NodeStyle::Socket, 100_000.0, 0.0),
    ];
    let graph = graph(Game::Poe1, nodes, &[]);
    let art = ring_art(true)?;
    let pointer = PointerMarks::default();
    let turning = |socket: u32, jewel: &str, art: Option<&TreeArt>| {
        let build = BuildMarks {
            jewel_radii: vec![(socket, full(960.0))],
            socket_jewels: [(socket, jewel.to_owned())].into_iter().collect(),
            ..BuildMarks::default()
        };
        let mut shown = scene(&graph, art, &build, &pointer);
        shown.camera = camera(0.1, (400.0, 300.0));
        has_turning_rings(&shown)
    };
    assert!(turning(1, "Cobalt Jewel", Some(&art)));
    assert!(!turning(2, "Cobalt Jewel", Some(&art)));
    assert!(!turning(1, "Cobalt Jewel", None));
    let abyss = "Heroic Tragedy\nBinding 100 souls to phylacteries to sustain Kurgal";
    assert!(!turning(1, abyss, Some(&art)));
    assert!((RING_FRAME_MS - 100.0).abs() < f64::EPSILON);
    Ok(())
}
