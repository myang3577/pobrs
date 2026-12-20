//! A local game install, read only: its tables, textures, and UI images. The asset and item art
//! exports read it.

mod dds_image;
mod tables;
mod textures;
mod ui_files;
mod ui_images;

use std::fs;
use std::path::PathBuf;

use pob_core::Game;
use pob_game_files::{GameFiles, SpecSchema, client_build};

pub(crate) use self::tables::{key, keys, read_table, text};
pub(crate) use self::textures::{Texture, read_texture};
pub use self::ui_files::UiFile;
pub(crate) use self::ui_files::{SHARED_HEADERS, export_ui_files, header_parts, headers};
pub(crate) use self::ui_images::UiImages;

/// A local game install and the layouts of its tables.
#[derive(Debug, Clone)]
pub struct GameInstall {
    /// The `Content.ggpk` pack of the game, or the Steam folder that holds `Bundles2`.
    pub install: PathBuf,
    /// Upstream `src/Export/spec.lua` at the pinned commit: the layouts of the game tables.
    pub spec: PathBuf,
    /// The pinned client build. Opening the install fails if the installed client differs.
    pub client_build: u32,
}

/// The files and table layouts of an open game install.
pub(crate) struct OpenInstall {
    pub(crate) game: Game,
    pub(crate) files: GameFiles,
    pub(crate) schema: SpecSchema,
}

impl GameInstall {
    /// The install of the command-line arguments `<Content.ggpk or Steam folder> <spec.lua>
    /// <client-build>`.
    ///
    /// # Errors
    ///
    /// Returns an error if the client build is not a number.
    pub fn parse([install, spec, client_build]: [&str; 3]) -> Result<Self, String> {
        Ok(Self {
            install: PathBuf::from(install),
            spec: PathBuf::from(spec),
            client_build: client_build
                .parse()
                .map_err(|err| format!("invalid client build '{client_build}': {err}"))?,
        })
    }

    /// Opens the install of `game` and reads its table layouts.
    ///
    /// # Errors
    ///
    /// Returns an error if the installed client build differs from the pin, or the install or the
    /// layouts do not read.
    pub(crate) fn open(&self, game: Game) -> Result<OpenInstall, String> {
        let installed = client_build(&self.install).map_err(|err| err.to_string())?;
        if installed != self.client_build {
            return Err(format!(
                "the installed {game} client is build {installed}, but docs/upstream-pins.toml pins \
                 client_build {}. Update the client, or update the pin with the upstream sync",
                self.client_build
            ));
        }
        let files = GameFiles::open(&self.install)
            .map_err(|err| format!("failed to open {}: {err}", self.install.display()))?;
        let spec = fs::read_to_string(&self.spec)
            .map_err(|err| format!("failed to read {}: {err}", self.spec.display()))?;
        let schema = SpecSchema::parse(&spec)
            .map_err(|err| format!("failed to parse {}: {err}", self.spec.display()))?;
        Ok(OpenInstall {
            game,
            files,
            schema,
        })
    }
}
