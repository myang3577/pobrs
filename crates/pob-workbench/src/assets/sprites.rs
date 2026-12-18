//! Decode exported sprite sheets for desktop rendering.

use std::path::Path;

use image::ImageReader;
use pob_core::Game;

use super::{AssetError, RgbaImage};
use crate::Workbench;

impl Workbench {
    /// Decodes an exported sprite sheet to tightly packed RGBA8 pixels.
    ///
    /// # Errors
    ///
    /// Returns an error if the asset path is invalid, the file is missing, or the image cannot
    /// be decoded.
    pub fn decode_sprite_sheet(&self, game: Game, sheet: &str) -> Result<RgbaImage, AssetError> {
        let path = self.resolve_asset(game, sheet)?;
        decode(&path)
    }
}

fn decode(path: &Path) -> Result<RgbaImage, AssetError> {
    let error = |message: String| AssetError::SpriteDecode {
        path: path.to_path_buf(),
        message,
    };
    let image = ImageReader::open(path)
        .map_err(|err| error(err.to_string()))?
        .decode()
        .map_err(|err| error(err.to_string()))?
        .into_rgba8();
    Ok(RgbaImage {
        width: image.width(),
        height: image.height(),
        pixels: image.into_raw(),
    })
}
