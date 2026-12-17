//! Tests of the tile grid and of the tiles of a layer.

use pob_tree_model::camera::Camera;
use pob_tree_model::color::Rgba;
use pob_tree_model::draw::{DrawItem, Fill, Glow, Segment, Shape, Stroke};
use pob_tree_model::geometry::{Point, Size};
use tiny_skia::{Pixmap, Transform};

use super::grid::{TILE_PX, TileGrid, paint_tiles};
use super::layer::{LayerKey, LayerSlot};
use crate::tabs::tree::raster::{ArtPixmaps, paint};

/// tiny-skia clips each edge at the border of its pixmap, so the anti-aliasing of an edge that
/// crosses a tile rounds a little differently than in one large pixmap. A missing item or an
/// offset of a pixel differs by far more.
const AA_TOLERANCE: u8 = 32;

const GRID: TileGrid = TileGrid {
    scale: 0.5,
    device: 2.0,
};

fn camera(x: f64, y: f64) -> Camera {
    Camera {
        scale: GRID.scale,
        offset: Point::new(x, y),
    }
}

#[test]
fn finds_the_tiles_that_meet_the_view() {
    // Tiles are 256 view pixels; the tree origin is at (10, 10) of the view.
    let tiles = GRID.tiles_in_view(camera(10.0, 10.0), Size::new(500.0, 200.0), 0);
    assert_eq!(
        tiles,
        vec![(-1, -1), (0, -1), (1, -1), (-1, 0), (0, 0), (1, 0)]
    );
    let ring = GRID.tiles_in_view(camera(10.0, 10.0), Size::new(500.0, 200.0), 1);
    assert_eq!(ring.len(), 5 * 4);
}

#[test]
fn paints_tiles_that_join_without_seams() -> Result<(), &'static str> {
    let items = vec![
        DrawItem::Clear(Rgba::rgb(10, 12, 16)),
        DrawItem::Stroke(Stroke::solid(
            vec![
                Segment::Line {
                    from: Point::new(-40.0, 30.0),
                    to: Point::new(500.0, 470.0),
                },
                Segment::Arc {
                    center: Point::new(256.0, 256.0),
                    radius: 120.0,
                    start: 0.3,
                    end: 2.9,
                    anticlockwise: false,
                },
            ],
            Rgba::rgb(232, 184, 74),
            2.5,
        )),
        DrawItem::Stroke(Stroke {
            glow: Some(Glow {
                color: Rgba::rgb(255, 176, 0),
                blur: 10.0,
            }),
            ..Stroke::solid(
                vec![Segment::Circle {
                    center: Point::new(250.0, 262.0),
                    radius: 9.0,
                }],
                Rgba::rgb(255, 90, 54),
                2.0,
            )
        }),
        DrawItem::Fill(Fill {
            shape: Shape::Circle {
                center: Point::new(256.0, 256.0),
                radius: 30.3,
            },
            color: Rgba::from_rgba8(79, 216, 235, 0.6),
        }),
    ];
    let tiles = [(0, 0), (1, 0), (0, 1), (1, 1)];
    let region = GRID.region(&tiles).ok_or("no region")?;
    let art = ArtPixmaps::default();
    let painted = paint_tiles(&items, (GRID, region), &tiles, &art, false);
    let side = TILE_PX * 2;
    let mut whole = Pixmap::new(side, side).ok_or("no pixmap")?;
    let margin = tiny_skia_offset(region.origin);
    paint(
        &mut whole.as_mut(),
        &art,
        Transform::from_translate(margin.0, margin.1).post_scale(GRID.device, GRID.device),
        &items,
    );
    for ((column, row), pixmap) in painted {
        let pixmap = pixmap.ok_or("an opaque tile always paints")?;
        for y in 0..TILE_PX {
            for x in 0..TILE_PX {
                let tile = pixmap.pixel(x, y).ok_or("no tile pixel")?;
                let at = (
                    x + column.unsigned_abs() * TILE_PX,
                    y + row.unsigned_abs() * TILE_PX,
                );
                let full = whole.pixel(at.0, at.1).ok_or("no full pixel")?;
                let channels = |pixel: tiny_skia::PremultipliedColorU8| {
                    [pixel.red(), pixel.green(), pixel.blue(), pixel.alpha()]
                };
                let near = channels(tile)
                    .iter()
                    .zip(channels(full))
                    .all(|(a, b)| a.abs_diff(b) <= AA_TOLERANCE);
                assert!(
                    near,
                    "tile ({column}, {row}) pixel ({x}, {y}): {tile:?} != {full:?}"
                );
            }
        }
    }
    Ok(())
}

/// The translation that puts the zoomed-tree origin of the tiles at the pixmap origin, for a
/// draw list of `origin`.
#[expect(clippy::cast_possible_truncation, reason = "test view pixels")]
fn tiny_skia_offset(origin: Point) -> (f32, f32) {
    (origin.x as f32, origin.y as f32)
}

fn key(revision: u64, scale: f64) -> LayerKey {
    LayerKey {
        revision,
        grid: TileGrid { scale, device: 2.0 },
    }
}

#[test]
fn asks_for_missing_tiles_once_while_a_job_runs() {
    let mut slot = LayerSlot::default();
    let visible = [(0, 0), (1, 0)];
    let prefetch = [(0, 0), (1, 0), (2, 0)];
    let first = slot.want(key(1, 1.0), (&visible, &prefetch, &prefetch));
    assert_eq!(first, Some(visible.to_vec()));
    assert_eq!(
        slot.want(key(1, 1.0), (&visible, &prefetch, &prefetch)),
        None
    );
    slot.finish(
        key(1, 1.0),
        visible.iter().map(|&tile| (tile, None)).collect(),
    );
    let next = slot.want(key(1, 1.0), (&visible, &prefetch, &prefetch));
    assert_eq!(
        next,
        Some(vec![(2, 0)]),
        "the prefetch ring follows the view"
    );
}

#[test]
fn drops_the_tiles_of_a_layer_that_is_no_longer_shown() {
    let mut slot = LayerSlot::default();
    let visible = [(0, 0)];
    let _ = slot.want(key(1, 1.0), (&visible, &visible, &visible));
    // The content changes before the job ends: its tiles are stale.
    let _ = slot.want(key(2, 1.0), (&visible, &visible, &visible));
    slot.finish(key(1, 1.0), vec![((0, 0), None)]);
    let again = slot.want(key(2, 1.0), (&visible, &visible, &visible));
    assert_eq!(
        again,
        Some(visible.to_vec()),
        "the new revision paints its own tiles"
    );
    assert!(slot.draws(camera(0.0, 0.0)).is_empty());
}
