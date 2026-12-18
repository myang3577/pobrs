//! Art of the tree: the connector art of the edges, as upstream `PassiveTree:BuildConnector`.

use pob_core::Game;
use pob_data_gen::tree::orbit_radii;

use super::{PixelRect, Sprite, TreeArt};
use crate::geometry::Size;
use crate::layout::GraphNode;

/// Upstream `PoE` 1 draws the `-3` orbit quarters and the thickness of straight lines at
/// `2 * 1.33` tree units per sprite pixel.
const POE1_CONNECTOR_SCALE: f64 = 2.66;
/// Upstream `PoE` 1 draws the tiles of straight lines `1.33` tree units long per sprite pixel.
const POE1_LINE_TILE_SCALE: f64 = 1.33;
/// An orbit radius matches an orbit of the tree constants when it is this close.
const ORBIT_RADIUS_TOLERANCE: f64 = 5.0;

/// Tree units per pixel of connector art, along and across the art.
#[derive(Clone, Copy)]
struct ConnectorScale {
    width: f64,
    height: f64,
    /// The thickness comes from the sheet pixels, not from the size before the export
    /// scaled the sheet down.
    raw_height: bool,
}

const POE1_ORBIT_SCALE: ConnectorScale = ConnectorScale {
    width: POE1_CONNECTOR_SCALE,
    height: POE1_CONNECTOR_SCALE,
    raw_height: false,
};
const POE1_STRAIGHT_SCALE: ConnectorScale = ConnectorScale {
    width: POE1_LINE_TILE_SCALE,
    height: POE1_CONNECTOR_SCALE,
    raw_height: true,
};
/// Upstream `PoE` 2 connector images are in tree units (`scaleImage = 1`).
const UNIT_SCALE: ConnectorScale = ConnectorScale {
    width: 1.0,
    height: 1.0,
    raw_height: false,
};

impl TreeArt {
    /// The connector art name of the edge between `from` and `to`, as upstream
    /// `PassiveTree:BuildConnector`: the art of an end node, such as `CharacterPlanned`, else the
    /// art of the tree in or out of an ascendancy, such as `Character`. Empty when the tree has
    /// no connector art names, as `PoE` 1 and the `PoE` 2 trees before 0.4.
    pub(crate) fn connector_art_name<'a>(
        &'a self,
        from: &'a GraphNode,
        to: &'a GraphNode,
    ) -> &'a str {
        if let Some(art) = from
            .connection_art
            .as_deref()
            .or(to.connection_art.as_deref())
        {
            return art;
        }
        let key = if from.ascendancy_name.is_some() {
            "ascendancy"
        } else {
            "default"
        };
        self.connection_art(key).unwrap_or_default()
    }

    /// The orbit number of an orbit of `radius` tree units, from 1. `None` for the center and
    /// for a radius that is not an orbit of the tree constants.
    pub(crate) fn orbit_index(&self, radius: f64) -> Option<usize> {
        orbit_radii(self.game)
            .iter()
            .enumerate()
            .skip(1)
            .find(|(_, orbit)| (*orbit - radius).abs() <= ORBIT_RADIUS_TOLERANCE)
            .map(|(index, _)| index)
    }

    /// The straight connector art of connector art name `art` in upstream state `state`
    /// (`Normal`, `Intermediate`, or `Active`), once it has loaded, and its size in tree units:
    /// the length of one tile and the thickness.
    pub(crate) fn straight_connector(&self, art: &str, state: &str) -> Option<(Sprite, Size)> {
        match self.game {
            Game::Poe1 => {
                let key = format!("LineConnector{state}");
                self.sheet_connector(&key, POE1_STRAIGHT_SCALE)
                    .or_else(|| self.standalone_connector(&key, POE1_STRAIGHT_SCALE))
            }
            Game::Poe2 => {
                self.standalone_connector(&format!("{art}LineConnector{state}"), UNIT_SCALE)
            }
        }
    }

    /// The orbit connector art of orbit number `orbit`, once it has loaded, and its size in
    /// tree units. The art is a quarter of the orbit ring in a square whose bottom-right corner
    /// is the orbit center, so its width is the outer radius of the ring.
    pub(crate) fn orbit_connector(
        &self,
        art: &str,
        orbit: usize,
        state: &str,
    ) -> Option<(Sprite, Size)> {
        match self.game {
            Game::Poe1 => self.sheet_connector(&format!("Orbit{orbit}{state}"), POE1_ORBIT_SCALE),
            Game::Poe2 => {
                self.standalone_connector(&format!("{art}Orbit{orbit}{state}"), UNIT_SCALE)
            }
        }
    }

    /// The connector sprite `key` of the `line` sheet.
    fn sheet_connector(&self, key: &str, scale: ConnectorScale) -> Option<(Sprite, Size)> {
        let sprite = *self.ready_sprite("line", key)?;
        let height = if scale.raw_height {
            sprite.rect.height
        } else {
            sprite.original.height
        };
        let size = Size::new(sprite.original.width * scale.width, height * scale.height);
        Some((sprite, size))
    }

    /// The standalone connector image `key`.
    fn standalone_connector(&self, key: &str, scale: ConnectorScale) -> Option<(Sprite, Size)> {
        let (image, pixels) = self.ready_image(key)?;
        let sprite = Sprite {
            image,
            rect: PixelRect {
                x: 0.0,
                y: 0.0,
                width: pixels.width,
                height: pixels.height,
            },
            original: pixels,
        };
        let size = Size::new(pixels.width * scale.width, pixels.height * scale.height);
        Some((sprite, size))
    }
}
