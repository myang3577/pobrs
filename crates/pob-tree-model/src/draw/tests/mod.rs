//! Tests of the layers of the draw list: what the base layer leaves out, what the overlay adds,
//! their order, and the nodes that an unmet unlock constraint hides.

mod atlas;
mod layering;
mod poe2_atlas;

use std::error::Error;

use pob_core::Game;

use super::items::{DrawItem, Segment, Shape};
use super::test_items::{camera, circles_in, line_with_locked_end, row, strokes};
use super::{DrawList, palette};
use crate::color::Rgba;
use crate::geometry::{Point, Size};
use crate::layout::{NodeStyle, TreeGraph};
use crate::overlay::{SocketRadius, test_radii};
use crate::scene::{BuildMarks, PointerMarks, TreeScene};

type TestResult = Result<(), Box<dyn Error>>;

const POWER: Rgba = Rgba::rgb(0x12, 0x34, 0x56);
const PREVIEW_RING: Rgba = Rgba::from_rgba8(255, 255, 255, 0.85);
const SOCKETED_RING: Rgba = Rgba::from_rgba8(232, 184, 74, 0.75);
const REFUND: Rgba = Rgba::rgb(0xff, 0x4d, 0x4f);
const FOCUS: Rgba = Rgba::rgb(0xff, 0x4f, 0xd8);

/// Nodes 1 and 2 allocated, a jewel in socket 4, a power ring, the search, and the focus on
/// node 3.
fn build() -> BuildMarks {
    BuildMarks {
        allocated: [1, 2].into_iter().collect(),
        jewel_radii: vec![(
            4,
            SocketRadius {
                inner: 0.0,
                outer: 300.0,
                increased: false,
            },
        )],
        radius_previews: test_radii::jewel_radii(Game::Poe1),
        power: vec![(3, POWER)],
        focused: Some(3),
        matches: vec![3],
        current_match: Some(3),
        ..BuildMarks::default()
    }
}

/// The hover on socket 4, the path to node 3, and the refund of node 2.
fn pointer() -> PointerMarks {
    PointerMarks {
        hover: Some(4),
        path: vec![3],
        refund: [2].into_iter().collect(),
        tracing: false,
    }
}

fn scene<'a>(
    graph: &'a TreeGraph,
    build: &'a BuildMarks,
    pointer: &'a PointerMarks,
) -> TreeScene<'a> {
    TreeScene {
        graph,
        art: None,
        camera: camera(1.0, (400.0, 300.0)),
        size: Size::new(800.0, 600.0),
        build,
        pointer,
        ring_clock: 0.0,
    }
}

fn count(items: &[DrawItem], color: Rgba) -> usize {
    circles_in(items, color).len()
}

/// The straight lines that the strokes of `items` draw.
fn lines(items: &[DrawItem]) -> usize {
    strokes(items)
        .into_iter()
        .flat_map(|stroke| &stroke.segments)
        .filter(|segment| matches!(segment, Segment::Line { .. }))
        .count()
}

/// The colors of the stroked circles of `items`, in drawing order.
fn ring_colors(items: &[DrawItem]) -> Vec<[u32; 4]> {
    strokes(items)
        .into_iter()
        .flat_map(|stroke| {
            let key = color_key(stroke.color);
            let circles = stroke
                .segments
                .iter()
                .filter(|segment| matches!(segment, Segment::Circle { .. }));
            circles.map(move |_| key)
        })
        .collect()
}

fn color_key(color: Rgba) -> [u32; 4] {
    [color.r, color.g, color.b, color.a].map(f32::to_bits)
}

#[test]
fn draws_the_base_layer_without_the_jewel_rings_and_the_marks_of_the_pointer() {
    let (graph, build, pointer) = (row(), build(), pointer());
    let items = DrawList::base(&scene(&graph, &build, &pointer)).items;
    for color in [palette::HOVER, palette::PATH, palette::MATCH, REFUND, FOCUS] {
        assert_eq!(count(&items, color), 0);
    }
    assert_eq!(count(&items, PREVIEW_RING), 0);
    assert_eq!((count(&items, SOCKETED_RING), count(&items, POWER)), (0, 1));
    assert_eq!(lines(&items), 3);
    assert_eq!(items.first(), Some(&DrawItem::Clear(palette::BACKGROUND)));
}

#[test]
fn draws_the_path_the_hover_and_the_jewel_rings_on_the_overlay() {
    let (graph, build, pointer) = (row(), build(), pointer());
    let items = DrawList::overlay(&scene(&graph, &build, &pointer)).items;
    // The path edge 2-3 and the refund edge 1-2.
    assert_eq!(lines(&items), 2);
    assert_eq!(
        (count(&items, palette::PATH), count(&items, palette::HOVER)),
        (1, 1)
    );
    assert_eq!(count(&items, PREVIEW_RING), 5);
    assert_eq!((count(&items, SOCKETED_RING), count(&items, POWER)), (1, 0));
    assert!(!items.iter().any(|item| matches!(item, DrawItem::Clear(_))));
}

#[test]
fn draws_the_jewel_rings_above_the_nodes_as_upstream() {
    let (graph, build, pointer) = (row(), build(), pointer());
    let scene = scene(&graph, &build, &pointer);
    let overlay = ring_colors(&DrawList::overlay(&scene).items);
    let hover = color_key(palette::HOVER);
    let last_hover = overlay.iter().rposition(|key| *key == hover);
    let first_preview = overlay
        .iter()
        .position(|key| *key == color_key(PREVIEW_RING));
    assert!(last_hover < first_preview);
    let whole = ring_colors(&DrawList::tree(&scene).items);
    let last_hover = whole.iter().rposition(|key| *key == hover);
    let first_socketed = whole
        .iter()
        .position(|key| *key == color_key(SOCKETED_RING));
    assert!(last_hover.is_some() && last_hover < first_socketed);
}

#[test]
fn draws_the_refund_search_and_focus_rings_on_the_overlay() {
    let (graph, build, pointer) = (row(), build(), pointer());
    let items = DrawList::overlay(&scene(&graph, &build, &pointer)).items;
    assert_eq!(count(&items, REFUND), 1);
    let search = (
        count(&items, palette::MATCH),
        count(&items, palette::MATCH_CURRENT),
    );
    assert_eq!(search, (1, 1));
    assert_eq!(count(&items, FOCUS), 1);
}

#[test]
fn the_base_and_the_overlay_draw_the_rings_of_the_whole_tree() {
    let (graph, build, pointer) = (row(), build(), pointer());
    let scene = scene(&graph, &build, &pointer);
    let mut layered = ring_colors(&DrawList::base(&scene).items);
    layered.extend(ring_colors(&DrawList::overlay(&scene).items));
    let mut whole = ring_colors(&DrawList::tree(&scene).items);
    layered.sort_unstable();
    whole.sort_unstable();
    assert_eq!(layered, whole);
}

#[test]
fn draws_the_refund_edges_below_the_nodes_as_upstream() -> TestResult {
    let (graph, build, pointer) = (row(), build(), pointer());
    let scene = scene(&graph, &build, &pointer);
    for items in [
        DrawList::overlay(&scene).items,
        DrawList::tree(&scene).items,
    ] {
        let edge = items
            .iter()
            .position(|item| {
                matches!(item, DrawItem::Stroke(stroke) if stroke.color == REFUND
                    && stroke.segments.iter().all(|segment| matches!(segment, Segment::Line { .. })))
            })
            .ok_or("no refund edge")?;
        // Nodes 1 and 2, the ends of the refund edge 1-2, draw over it.
        let above = disc_centers(items.get(edge..).unwrap_or_default());
        for center in [Point::new(400.0, 300.0), Point::new(500.0, 300.0)] {
            assert!(above.contains(&center), "{center:?}");
        }
    }
    Ok(())
}

/// The centers of the discs of `items`.
fn disc_centers(items: &[DrawItem]) -> Vec<Point> {
    items
        .iter()
        .filter_map(|item| match item {
            DrawItem::Fill(fill) => match fill.shape {
                Shape::Circle { center, .. } => Some(center),
                _ => None,
            },
            _ => None,
        })
        .collect()
}

#[test]
fn hides_the_nodes_and_edges_of_an_unmet_unlock_constraint() -> TestResult {
    let graph = line_with_locked_end(NodeStyle::Normal, &[(1, 2), (2, 3)]);
    let build = BuildMarks {
        allocated: [1].into_iter().collect(),
        ..BuildMarks::default()
    };
    let idle = PointerMarks::default();
    let items = DrawList::tree(&scene(&graph, &build, &idle)).items;
    let locked_center = Point::new(600.0, 300.0);
    assert!(!disc_centers(&items).contains(&locked_center));
    assert_eq!(lines(&items), 1);
    // The overlay of a hover on the locked node draws neither the node nor its path edge.
    let hover = PointerMarks {
        hover: Some(3),
        path: vec![2, 3],
        ..PointerMarks::default()
    };
    let overlay = DrawList::overlay(&scene(&graph, &build, &hover)).items;
    let centers = disc_centers(&overlay);
    assert!(!centers.contains(&locked_center));
    assert!(centers.contains(&Point::new(500.0, 300.0)));
    let path = strokes(&overlay)
        .into_iter()
        .find(|stroke| stroke.color == palette::PATH)
        .ok_or("no path stroke")?;
    assert_eq!(path.segments.len(), 1);
    Ok(())
}
