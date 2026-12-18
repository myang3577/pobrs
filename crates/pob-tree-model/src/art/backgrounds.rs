//! The background art of a tree version: the background tile, the class illustrations, and the
//! ascendancy art of `PoE` 1.

use super::{ImageId, PixelRect, Sprite, TreeArt};
use crate::camera::Camera;
use crate::draw::TileFill;
use crate::geometry::{Point, Size};

/// Upstream `PoE` 1 draws the tile at `width * 1.33 * 2.5` tree units.
const TILE_SCALE: f64 = 3.325;
/// A smaller tile is noise, so the plain background color shows instead.
const MIN_TILE_PX: f64 = 6.0;

/// The class illustration of each `PoE` 1 class start, by upstream node name: the stem of its
/// image and its position in tree units.
const CLASS_ILLUSTRATIONS: [(&str, &str, f64, f64); 6] = [
    ("DUELIST", "StrDex", -150.0, 2350.0),
    ("MARAUDER", "Str", -2750.0, 1600.0),
    ("RANGER", "Dex", 2550.0, 1600.0),
    ("SIX", "DexInt", 2350.0, -1950.0),
    ("TEMPLAR", "StrInt", -2100.0, -1500.0),
    ("WITCH", "Int", -250.0, -2200.0),
];

/// The image of one background tile: the image, its pixel size, and the width of one tile in
/// tree units.
struct TileSource {
    image: ImageId,
    size: Size,
    tree_width: f64,
}

impl TreeArt {
    /// The `Background2` or `Background1` sprite as a tile, when it fills its whole sheet. A
    /// pattern repeats the whole image, so the sheet must be the tile.
    fn sprite_tile_source(&self) -> Option<TileSource> {
        let sprite = self
            .ready_sprite("background", "Background2")
            .or_else(|| self.ready_sprite("background", "Background1"))?;
        let size = self.loaded_size(sprite.image)?;
        let rect = sprite.rect;
        let whole = rect.x <= 0.0
            && rect.y <= 0.0
            && (size.width - rect.width).abs() < f64::EPSILON
            && (size.height - rect.height).abs() < f64::EPSILON;
        (whole && rect.width > 0.0).then_some(TileSource {
            image: sprite.image,
            size,
            tree_width: sprite.original.width * TILE_SCALE,
        })
    }

    /// The standalone `Background2` image, else the background sprite.
    fn tile_source(&self) -> Option<TileSource> {
        match self.ready_image("Background2") {
            Some((image, size)) => Some(TileSource {
                image,
                size,
                tree_width: size.width * TILE_SCALE,
            }),
            None => self.sprite_tile_source(),
        }
    }

    /// The upstream background tile at the zoom of `camera`, pinned to the tree origin so that
    /// it pans with the tree. `None` while it loads, or when a tile would be smaller than 6
    /// pixels.
    pub(crate) fn background_tile(&self, camera: Camera) -> Option<TileFill> {
        let source = self.tile_source()?;
        let width = source.tree_width * camera.scale;
        if width < MIN_TILE_PX {
            return None;
        }
        Some(TileFill {
            image: source.image,
            origin: camera.offset,
            tile: source.size.scaled(width / source.size.width),
        })
    }

    /// The `Classes<Name>` background art of a `PoE` 1 ascendancy: in a `*Bloodline` sheet, else
    /// in `ascendancy`, as upstream `PassiveTree.lua` uses the id without spaces.
    pub(crate) fn poe1_ascendancy_art(&self, ascendancy: &str) -> Option<&Sprite> {
        let key: String = std::iter::once("Classes")
            .flat_map(str::chars)
            .chain(ascendancy.chars().filter(char::is_ascii_alphanumeric))
            .collect();
        let mut bloodlines: Vec<&str> = self
            .sprites
            .keys()
            .map(String::as_str)
            .filter(|category| category.ends_with("Bloodline"))
            .collect();
        bloodlines.sort_unstable();
        bloodlines
            .into_iter()
            .chain(std::iter::once("ascendancy"))
            .find_map(|category| self.sprite(category, &key))
    }

    /// The `PoE` 1 class illustration of the class start named `class_name`, once it has loaded:
    /// the whole image as a sprite, and its center in tree units. The tree version must list it.
    pub(crate) fn class_illustration(&self, class_name: &str) -> Option<(Sprite, Point)> {
        let &(_, stem, x, y) = CLASS_ILLUSTRATIONS
            .iter()
            .find(|(name, ..)| name.eq_ignore_ascii_case(class_name))?;
        let suffix = format!("/{stem}.png");
        if !self
            .extra_images
            .iter()
            .any(|extra| extra.image.ends_with(&suffix))
        {
            return None;
        }
        let (image, size) = self.ready_image(&format!("Background{stem}"))?;
        let rect = PixelRect {
            x: 0.0,
            y: 0.0,
            width: size.width,
            height: size.height,
        };
        let sprite = Sprite {
            image,
            rect,
            original: size,
        };
        Some((sprite, Point::new(x, y)))
    }
}

#[cfg(test)]
mod tests;
