//! Selects drawable layers and projects their tiles into the view.

use std::sync::Arc;

use gpui::RenderImage;
use pob_tree_model::camera::Camera;
use pob_tree_model::geometry::{Point, Size};

use super::{Layer, LayerSlot};

#[derive(Debug, Clone)]
pub(crate) struct TileDraw {
    pub(crate) image: Arc<RenderImage>,
    pub(crate) origin: Point,
    pub(crate) size: Size,
}

impl LayerSlot {
    /// An opaque fallback draws under the current tiles. A transparent fallback draws alone.
    pub(crate) fn draws(&self, camera: Camera, view: Size) -> Vec<TileDraw> {
        let fallback = self.fallback(camera, view);
        let layers = if self.transparent {
            [fallback.or(self.current.as_ref()), None]
        } else {
            [fallback, self.current.as_ref()]
        };
        let mut draws = Vec::new();
        for layer in layers.into_iter().flatten() {
            let grid = layer.key.grid;
            let zoom = camera.scale / grid.scale;
            let side = grid.tile_side() * zoom;
            for (&tile, image) in &layer.tiles {
                let Some(image) = image else {
                    continue;
                };
                let at = grid.tile_origin(tile);
                let origin = Point::new(
                    at.x.mul_add(zoom, camera.offset.x),
                    at.y.mul_add(zoom, camera.offset.y),
                );
                if origin.x < view.width
                    && origin.x + side > 0.0
                    && origin.y < view.height
                    && origin.y + side > 0.0
                {
                    draws.push(TileDraw {
                        image: Arc::clone(image),
                        origin,
                        size: Size::new(side, side),
                    });
                }
            }
        }
        draws
    }

    fn fallback(&self, camera: Camera, view: Size) -> Option<&Layer> {
        if self.current.as_ref().is_some_and(|layer| layer.covered) {
            return None;
        }
        if self.transparent
            || self
                .previous
                .as_ref()
                .is_some_and(|layer| covers_view(layer, camera, view))
        {
            return self.previous.as_ref();
        }
        // During continuous zoom, a prepared, older scale can cover more of the next view.
        self.recent
            .newest_first()
            .find(|layer| covers_view(layer, camera, view))
            .or(self.previous.as_ref())
    }
}

fn covers_view(layer: &Layer, camera: Camera, view: Size) -> bool {
    let grid = layer.key.grid;
    let ratio = grid.scale / camera.scale;
    let on_grid = Camera {
        scale: grid.scale,
        offset: Point::new(camera.offset.x * ratio, camera.offset.y * ratio),
    };
    layer.covers(&grid.tiles_in_view(on_grid, view.scaled(ratio), 0))
}
