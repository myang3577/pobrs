//! Tests of tile selection and rasterization.

use pob_tree_model::camera::Camera;
use pob_tree_model::color::Rgba;
use pob_tree_model::draw::{DrawItem, Fill, Glow, Segment, Shape, Stroke};
use pob_tree_model::geometry::{Point, Size};
use tiny_skia::{Pixmap, Transform};

use super::batch::RasterTicket;
use super::grid::{TILE_PX, TileGrid, paint_tiles};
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
                    counterclockwise: false,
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
    let painted = paint_tiles(
        &items,
        (GRID, region),
        &tiles,
        &art,
        false,
        &RasterTicket::default(),
    );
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

#[test]
fn prepared_tiles_cover_one_zoom_out_event_about_any_point() -> Result<(), &'static str> {
    use super::area::tile_sets;
    use crate::tabs::tree::canvas::snapped;
    use crate::tabs::tree::interaction::zoom::{pinch_zoom_factor, wheel_zoom_factor};

    let view = Size::new(1680.0, 960.0);
    let steps = [
        wheel_zoom_factor(24.0, false),
        wheel_zoom_factor(1e6, false),
        pinch_zoom_factor(-0.05).ok_or("missing pinch factor")?,
        pinch_zoom_factor(-0.35).ok_or("missing pinch factor")?,
    ];
    let anchors = [
        Point::default(),
        Point::new(view.width, 0.0),
        Point::new(0.0, view.height),
        Point::new(view.width, view.height),
        Point::new(view.width / 2.0, view.height / 2.0),
    ];
    for device in [1.0, 1.5, 2.0] {
        let start = snapped(camera(753.0, 451.5), device);
        let grid = TileGrid {
            scale: start.scale,
            device,
        };
        let [_, prepared, _] = tile_sets(grid, start, view);
        for step in steps {
            for anchor in anchors {
                let next = snapped(start.zoom_at(step, anchor), device);
                let ratio = start.scale / next.scale;
                let on_grid = Camera {
                    scale: start.scale,
                    offset: Point::new(next.offset.x * ratio, next.offset.y * ratio),
                };
                let shown = grid.tiles_in_view(on_grid, view.scaled(ratio), 0);
                assert!(
                    shown.iter().all(|tile| prepared.contains(tile)),
                    "zoom {step} about {anchor:?} at device scale {device}"
                );
            }
        }
    }
    Ok(())
}
