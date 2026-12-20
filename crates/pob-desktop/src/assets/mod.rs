//! GPUI [`AssetSource`] backed by the process-wide [`pob_session::assets::AssetStore`], and the
//! lazy decoded item art cache.

pub mod item_art;
#[cfg(test)]
mod item_art_tests;

use std::borrow::Cow;

use gpui::{AssetSource, Result, SharedString};
use pob_core::Game;
use pob_session::assets::{AssetError, AssetStore};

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
