//! The picture behind the art of a map of `PoE` 1. The art of such a map is only a symbol or a
//! number, which the game draws on the map of the current version of the Atlas.

use std::borrow::Cow;

use pob_core::Game;

use crate::assets::dds::{RgbaImage, draw_over};
use crate::assets::game_files::{OpenInstall, read_table, read_texture, text};

/// The folder of the symbols and the numbers.
const SYMBOLS_ROOT: &str = "art/2ditems/maps/atlas2maps/new/";

/// The map of the current version of the Atlas. `None` for `PoE` 2, whose art is complete.
pub(super) struct MapBackground(Option<RgbaImage>);

impl MapBackground {
    pub(super) fn load(install: &OpenInstall) -> Result<Self, String> {
        if install.game == Game::Poe2 {
            return Ok(Self(None));
        }
        let series = read_table(install, "MapSeries")?;
        let current = series.rows().last().ok_or("MapSeries has no row")?;
        let path = text(current, "BaseIcon_DDSFile")?;
        let image = read_texture(&install.files, &path)?.require(&path)?;
        Ok(Self(Some(image)))
    }

    /// The complete picture of the art `image` with the path `dds_path`.
    pub(super) fn complete<'a>(
        &self,
        dds_path: &str,
        image: &'a RgbaImage,
    ) -> Result<Cow<'a, RgbaImage>, String> {
        match &self.0 {
            Some(map) if dds_path.to_ascii_lowercase().starts_with(SYMBOLS_ROOT) => {
                let picture = draw_over(map, image).map_err(|err| format!("{dds_path}: {err}"))?;
                Ok(Cow::Owned(picture))
            }
            _ => Ok(Cow::Borrowed(image)),
        }
    }
}
