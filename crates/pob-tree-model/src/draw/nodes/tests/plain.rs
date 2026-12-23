//! Tests of the nodes as plain shapes.

use std::error::Error;

use pob_core::Game;

use super::{CENTER, Drawing, close, fills, sprites, strokes};
use crate::color::Rgba;
use crate::draw::items::{Segment, Shape};
use crate::draw::palette;
use crate::layout::NodeStyle;
use crate::overlay::{PowerHeatmap, WeaponSet};
use crate::test_support;

/// A drawing without art of one node of `kind` at the tree origin.
fn plain(kind: NodeStyle) -> Drawing {
    Drawing::new(
        Game::Poe1,
        vec![test_support::node(1, kind, 0.0, 0.0)],
        None,
    )
}

/// The radius and the color of each disc. A polygon shows as minus its vertex count.
fn shapes(drawing: &Drawing) -> Vec<(f64, Rgba)> {
    fills(&drawing.items())
        .iter()
        .map(|fill| match &fill.shape {
            Shape::Circle { radius, .. } => (*radius, fill.color),
            Shape::Polygon(points) => (
                -f64::from(u32::try_from(points.len()).unwrap_or(0)),
                fill.color,
            ),
            Shape::Annulus { .. } => (f64::NAN, fill.color),
        })
        .collect()
}

#[test]
fn draws_plain_shapes_without_art() {
    let items = plain(NodeStyle::Normal).items();
    assert_eq!(sprites(&items).len(), 0);
    assert_eq!(fills(&items).len(), 1);
}

#[test]
fn grows_allocated_and_path_nodes_and_rings_the_path_and_the_hover() {
    let mut drawing = plain(NodeStyle::Normal).allocated(&[1]);
    // A normal node is 18 tree units: 9 pixels at scale 0.5, and 1.2 times that allocated.
    let allocated = shapes(&drawing);
    assert_eq!(allocated.len(), 1);
    assert!(close(allocated[0].0, 9.0 * 1.2));
    assert_eq!(allocated[0].1, palette::ALLOCATED_NODE);
    drawing.build.allocated.clear();
    drawing.pointer.path = vec![1];
    drawing.pointer.hover = Some(1);
    let on_path = shapes(&drawing);
    assert!(close(on_path[0].0, 9.0 * 1.2));
    assert_eq!(on_path[0].1, palette::PATH);
    let items = drawing.items();
    let rings: Vec<_> = strokes(&items)
        .iter()
        .map(|stroke| (stroke.color, stroke.segments.clone()))
        .collect();
    let circle = vec![Segment::Circle {
        center: CENTER,
        radius: 12.0,
    }];
    assert_eq!(
        rings,
        [(palette::PATH, circle.clone()), (palette::HOVER, circle)]
    );
}

#[test]
fn colors_an_allocated_weapon_set_node_with_the_colors_of_its_set() {
    let mut drawing = plain(NodeStyle::Notable).allocated(&[1]);
    drawing.build.weapon_sets.third.insert(1);
    let set = WeaponSet::Third;
    // A notable is 30 tree units: 15 pixels, and 18 allocated.
    let colors: Vec<_> = shapes(&drawing).iter().map(|&(_, color)| color).collect();
    assert_eq!(
        colors,
        [set.edge_color(), palette::BACKGROUND, set.node_color()]
    );
    assert!(close(shapes(&drawing)[2].0, 18.0 * 0.62));
}

#[test]
fn draws_the_frame_of_each_kind() {
    let kind = NodeStyle::Socket;
    let (fill, frame) = (palette::kind_color(kind), palette::frame_color(kind));
    assert_eq!(
        shapes(&plain(kind)),
        [
            (15.0, frame),
            (15.0 * 0.68, palette::BACKGROUND),
            (15.0 * 0.32, fill),
        ]
    );
    let kind = NodeStyle::Start;
    let (fill, frame) = (palette::kind_color(kind), palette::frame_color(kind));
    assert_eq!(
        shapes(&plain(kind)),
        [
            (15.0, frame),
            (15.0 * 0.82, palette::BACKGROUND),
            (15.0 * 0.66, fill),
            (15.0 * 0.4, palette::BACKGROUND),
            (15.0 * 0.22, frame),
        ]
    );
    let kind = NodeStyle::Mastery;
    assert_eq!(
        shapes(&plain(kind)),
        [
            (14.0, palette::kind_color(kind)),
            (-8.0, palette::frame_color(kind)),
        ]
    );
}

#[test]
fn draws_a_keystone_as_a_diamond_frame_around_a_disc() -> Result<(), Box<dyn Error>> {
    let items = plain(NodeStyle::Keystone).items();
    let [outer, gap, disc] = fills(&items)[..] else {
        return Err("a keystone fills three shapes".into());
    };
    // A keystone is 42 tree units: 21 pixels. Its first vertex is at the top.
    let Shape::Polygon(points) = &outer.shape else {
        return Err("the frame is a polygon".into());
    };
    assert_eq!(points.len(), 4);
    assert!(close(points[0].x, CENTER.x) && close(points[0].y, CENTER.y - 21.0 * 1.3));
    assert!(close(points[1].x, CENTER.x + 21.0 * 1.3) && close(points[1].y, CENTER.y));
    assert_eq!(gap.color, palette::BACKGROUND);
    assert!(matches!(disc.shape, Shape::Circle { radius, .. } if close(radius, 21.0 * 0.7)));
    Ok(())
}

#[test]
fn draws_a_plain_disc_below_the_smallest_frame_and_culls_off_the_view() {
    let mut drawing = plain(NodeStyle::Notable);
    let color = palette::kind_color(NodeStyle::Notable);
    drawing.scale = 0.1;
    // 30 tree units are 3 pixels: too small for a frame.
    let small = shapes(&drawing);
    assert_eq!(small.len(), 1);
    assert!(close(small[0].0, 3.0) && small[0].1 == color);
    drawing.scale = 0.01;
    assert_eq!(shapes(&drawing), [(1.5, color)]);
    let far = Drawing::new(
        Game::Poe1,
        vec![test_support::node(1, NodeStyle::Normal, 2_000.0, 0.0)],
        None,
    );
    assert_eq!(far.items().len(), 0);
}

#[test]
fn the_power_heatmap_fills_plain_unallocated_nodes() {
    let mut drawing = plain(NodeStyle::Normal);
    drawing.build.power = Some(PowerHeatmap::default());
    let colors = |drawing: &Drawing| -> Vec<Rgba> {
        shapes(drawing).iter().map(|&(_, color)| color).collect()
    };
    assert_eq!(colors(&drawing), [Rgba::rgb(0, 0, 0)]);
    let drawing = drawing.allocated(&[1]);
    assert_eq!(colors(&drawing), [palette::ALLOCATED_NODE]);
}
