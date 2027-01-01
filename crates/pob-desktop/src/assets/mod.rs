//! GPUI [`AssetSource`] backed by the process-wide [`pob_session::assets::AssetStore`], and the
//! lazy decoded item art cache, and the pictures of rows.

pub mod item_art;
#[cfg(test)]
mod item_art_tests;
pub(crate) mod row_icon;
#[cfg(test)]
mod row_icon_tests;

use std::borrow::Cow;
use std::sync::Arc;

use gpui::{AssetSource, RenderImage, Result, SharedString};
use pob_core::Game;
use pob_data_gen::assets::SpriteRect;
use pob_session::assets::{AssetError, AssetStore, RgbaImage};

/// Formats a canonical GPUI asset path for `game` and a path relative to `<data>/assets/<game>/`.
#[must_use]
pub fn asset_path(game: Game, rel_path: &str) -> String {
    format!("{game}/{rel_path}")
}

/// Parses `"<game>/<rel_path>"` into its game and relative asset path.
fn parse_asset_path(path: &str) -> Option<(Game, &str)> {
    let (prefix, rel) = path.split_once('/')?;
    let game = match prefix {
        "poe1" => Game::Poe1,
        "poe2" => Game::Poe2,
        _ => return None,
    };
    (!rel.is_empty()).then_some((game, rel))
}

/// The `rect` sprite of the decoded sprite sheet `sheet` as a GPUI image. `None` when the
/// sprite is empty or outside the sheet.
#[must_use]
pub fn sprite_image(sheet: &RgbaImage, rect: &SpriteRect) -> Option<Arc<RenderImage>> {
    let end_x = rect.x.saturating_add(rect.w).min(sheet.width);
    let end_y = rect.y.saturating_add(rect.h).min(sheet.height);
    let crop_w = end_x.checked_sub(rect.x)?;
    let crop_h = end_y.checked_sub(rect.y)?;
    if crop_w == 0 || crop_h == 0 {
        return None;
    }
    let mut pixels = Vec::with_capacity(usize::try_from(crop_w * crop_h * 4).ok()?);
    let row_stride = usize::try_from(sheet.width).ok()? * 4;
    let start_x = usize::try_from(rect.x).ok()? * 4;
    let copy_len = usize::try_from(crop_w).ok()? * 4;
    for y in rect.y..end_y {
        let row_start = usize::try_from(y).ok()? * row_stride + start_x;
        let slice = sheet.pixels.get(row_start..row_start + copy_len)?;
        for px_chunk in slice.as_chunks::<4>().0 {
            // GPUI RenderImage expects BGRA pixels.
            pixels.extend_from_slice(&[px_chunk[2], px_chunk[1], px_chunk[0], px_chunk[3]]);
        }
    }
    let buffer = image::RgbaImage::from_raw(crop_w, crop_h, pixels)?;
    Some(Arc::new(RenderImage::new(vec![image::Frame::new(buffer)])))
}

/// Loads exported visual assets through [`AssetStore::resolve_asset`].
#[derive(Clone, Debug)]
pub struct GameAssets {
    assets: AssetStore,
}

impl GameAssets {
    /// Creates an asset source backed by `assets`.
    #[must_use]
    pub const fn new(assets: AssetStore) -> Self {
        Self { assets }
    }
}

impl AssetSource for GameAssets {
    fn load(&self, path: &str) -> Result<Option<Cow<'static, [u8]>>> {
        let Some((game, rel_path)) = parse_asset_path(path) else {
            return Ok(None);
        };
        match self.assets.resolve_asset(game, rel_path) {
            Ok(resolved) => {
                let bytes = std::fs::read(resolved)?;
                Ok(Some(Cow::Owned(bytes)))
            }
            Err(AssetError::NotFound) => Ok(None),
            Err(err) => Err(err.into()),
        }
    }

    fn list(&self, _path: &str) -> Result<Vec<SharedString>> {
        Ok(Vec::new())
    }
}

#[cfg(test)]
mod tests {
    use pob_core::Game;

    use super::{asset_path, parse_asset_path};

    #[test]
    fn formats_and_parses_asset_paths() {
        let path = asset_path(Game::Poe1, "sprites/frame.png");
        assert_eq!(path, "poe1/sprites/frame.png");
        assert_eq!(
            parse_asset_path(&path),
            Some((Game::Poe1, "sprites/frame.png"))
        );
        assert_eq!(
            parse_asset_path("poe2/tree/bg.webp"),
            Some((Game::Poe2, "tree/bg.webp"))
        );
        assert_eq!(parse_asset_path("unknown/a.png"), None);
        assert_eq!(parse_asset_path("poe1/"), None);
        assert_eq!(parse_asset_path("plain.png"), None);
    }
}
