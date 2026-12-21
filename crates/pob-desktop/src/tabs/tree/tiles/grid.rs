//! The grid of raster tiles over the zoomed tree, and the paint of a layer of tiles.
//!
//! Tiles are fixed in the zoomed tree: tree point `p` is at `p * scale` in the grid. A pan
//! moves the tiles and paints none again; a zoom paints new tiles.

use pob_tree_model::camera::Camera;
use pob_tree_model::draw::DrawItem;
use pob_tree_model::geometry::{Point, Size};
use tiny_skia::{Pixmap, Transform};

use super::batch::RasterTicket;
use crate::tabs::tree::raster::{ArtPixmaps, item_bounds, paint};

/// The side of a tile in device pixels.
pub(crate) const TILE_PX: u32 = 512;
/// The view pixels around the painted tiles that a draw list of them still reads, so that text
/// whose center is off the tiles still paints its part on them.
pub(crate) const REGION_MARGIN: f64 = 192.0;

/// The largest relative scale difference of two grids with the same tiles. A zoom out and back
/// by the same factor rounds, so it does not always return to the same scale bits.
const SCALE_TOLERANCE: f64 = 1e-9;

/// A tile: its column and row in the grid.
pub(crate) type TileIndex = (i32, i32);

/// The tile grid of one zoom.
#[derive(Debug, Clone, Copy)]
pub(crate) struct TileGrid {
    /// The camera scale: view pixels per tree unit.
    pub(crate) scale: f64,
    /// Device pixels per view pixel.
    pub(crate) device: f32,
}

/// A rectangle of the zoomed tree, in view pixels.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Region {
    pub(crate) origin: Point,
    pub(crate) size: Size,
}

impl TileGrid {
    /// Whether `other` has the same tiles: the same device scale and a scale within
    /// [`SCALE_TOLERANCE`].
    #[expect(
        clippy::float_cmp,
        reason = "the device scale is copied from the window, so equal scales are bit-equal"
    )]
    pub(crate) fn matches(self, other: Self) -> bool {
        self.device == other.device
            && (self.scale - other.scale).abs() <= SCALE_TOLERANCE * self.scale
    }

    /// The side of a tile in view pixels.
    pub(crate) fn tile_side(self) -> f64 {
        f64::from(TILE_PX) / f64::from(self.device)
    }

    /// The zoomed-tree position of the top-left corner of `tile`.
    pub(crate) fn tile_origin(self, (column, row): TileIndex) -> Point {
        let side = self.tile_side();
        Point::new(f64::from(column) * side, f64::from(row) * side)
    }

    /// The tiles that meet a view of `size` under `camera`, and `ring` more tiles around.
    pub(crate) fn tiles_in_view(self, camera: Camera, view: Size, ring: i32) -> Vec<TileIndex> {
        let side = self.tile_side();
        let index = |value: f64| {
            #[expect(
                clippy::cast_possible_truncation,
                reason = "the zoomed tree spans a few thousand tiles at most"
            )]
            let index = (value / side).floor() as i32;
            index
        };
        let (left, top) = (index(-camera.offset.x), index(-camera.offset.y));
        let right = index(view.width - camera.offset.x);
        let bottom = index(view.height - camera.offset.y);
        let mut tiles = Vec::new();
        for row in top - ring..=bottom + ring {
            for column in left - ring..=right + ring {
                tiles.push((column, row));
            }
        }
        tiles
    }

    /// The region of `tiles` with [`REGION_MARGIN`] around.
    pub(crate) fn region(self, tiles: &[TileIndex]) -> Option<Region> {
        let side = self.tile_side();
        let columns = tiles.iter().map(|tile| tile.0);
        let rows = tiles.iter().map(|tile| tile.1);
        let (left, right) = (columns.clone().min()?, columns.max()?);
        let (top, bottom) = (rows.clone().min()?, rows.max()?);
        let origin = self.tile_origin((left, top));
        Some(Region {
            origin: Point::new(origin.x - REGION_MARGIN, origin.y - REGION_MARGIN),
            size: Size::new(
                f64::from(right - left + 1) * side + REGION_MARGIN * 2.0,
                f64::from(bottom - top + 1) * side + REGION_MARGIN * 2.0,
            ),
        })
    }

    /// The camera that draws `region` into a view of its size.
    pub(crate) fn region_camera(self, region: Region) -> Camera {
        Camera {
            scale: self.scale,
            offset: Point::new(-region.origin.x, -region.origin.y),
        }
    }
}

/// Paints the items of a draw list of `region` into each of `tiles`. Each tile paints only the
/// items that meet it. `transparent` leaves the tiles clear under the items, for a layer over
/// other tiles; such a layer skips the tiles without items. The tiles paint on all cores.
pub(crate) fn paint_tiles(
    items: &[DrawItem],
    (grid, region): (TileGrid, Region),
    tiles: &[TileIndex],
    art: &ArtPixmaps,
    transparent: bool,
    ticket: &RasterTicket,
) -> Vec<(TileIndex, Option<Pixmap>)> {
    let glow_reach = 1.0 / f64::from(grid.device);
    let bounds: Vec<_> = items
        .iter()
        .map(|item| item_bounds(item, glow_reach))
        .collect();
    let side = grid.tile_side();
    let paint_one = |tile: TileIndex| {
        let origin = grid.tile_origin(tile);
        let view_origin = Point::new(origin.x - region.origin.x, origin.y - region.origin.y);
        let picked: Vec<&DrawItem> = items
            .iter()
            .zip(&bounds)
            .filter(|(_, bounds)| {
                bounds.is_none_or(|bounds| bounds.meets(view_origin, Size::new(side, side)))
            })
            .map(|(item, _)| item)
            .collect();
        if transparent && picked.is_empty() {
            return (tile, None);
        }
        let mut pixmap = Pixmap::new(TILE_PX, TILE_PX);
        if let Some(pixmap) = &mut pixmap {
            let transform = Transform::from_translate(
                -crate::tabs::tree::raster::view_f32(view_origin.x),
                -crate::tabs::tree::raster::view_f32(view_origin.y),
            )
            .post_scale(grid.device, grid.device);
            paint(&mut pixmap.as_mut(), art, transform, picked);
        }
        (tile, pixmap)
    };
    let threads = std::thread::available_parallelism().map_or(1, std::num::NonZero::get);
    let chunk = tiles.len().div_ceil(threads).max(1);
    std::thread::scope(|scope| {
        let handles: Vec<_> = tiles
            .chunks(chunk)
            .map(|chunk| {
                scope.spawn(|| {
                    chunk
                        .iter()
                        .take_while(|_| !ticket.canceled())
                        .map(|&tile| paint_one(tile))
                        .collect::<Vec<_>>()
                })
            })
            .collect();
        handles
            .into_iter()
            .flat_map(|handle| handle.join().unwrap_or_default())
            .collect()
    })
}
