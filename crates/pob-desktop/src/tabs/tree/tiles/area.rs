//! Tile regions to show, prepare, and retain while panning.

use pob_tree_model::camera::{Camera, MIN_SCALE};
use pob_tree_model::geometry::{Point, Size};

use super::grid::{TileGrid, TileIndex};
use crate::tabs::tree::interaction::zoom::zoom_out_margin;

/// The tiles of the view, of the view and its prepared zoom-out margin, and of the margin and
/// one ring more to keep.
pub(crate) fn tile_sets(grid: TileGrid, camera: Camera, view: Size) -> [Vec<TileIndex>; 3] {
    if view.is_empty() {
        return Default::default();
    }

    // At an edge anchor the entire expansion can be on the opposite side.
    let fraction = zoom_out_margin().min((camera.scale / MIN_SCALE - 1.0).max(0.0));
    let snap = 1.0 / f64::from(grid.device);
    let x = view.width.mul_add(fraction, snap);
    let y = view.height.mul_add(fraction, snap);
    let expanded = Size::new(view.width + 2.0 * x, view.height + 2.0 * y);
    let shifted = Camera {
        offset: Point::new(camera.offset.x + x, camera.offset.y + y),
        ..camera
    };
    [
        grid.tiles_in_view(camera, view, 0),
        grid.tiles_in_view(shifted, expanded, 0),
        grid.tiles_in_view(shifted, expanded, 1),
    ]
}
