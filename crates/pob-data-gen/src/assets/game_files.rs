//! A local game install, read only: its tables, textures, and UI images. The asset, item art,
//! and game-data table exports read it.

mod dds_image;
mod schema;
#[cfg(test)]
mod schema_tests;
mod tables;
mod textures;
mod ui_files;
mod ui_images;

use std::path::PathBuf;

use pob_core::Game;
use pob_game_files::{GameFiles, SpecSchema, client_build};

pub use self::schema::{convert_spec_lua_to_json, vendored_schema};
pub(crate) use self::tables::{key, keys, read_table, text};
pub(crate) use self::textures::{Texture, read_texture};
pub use self::ui_files::UiFile;
pub(crate) use self::ui_files::{SHARED_HEADERS, export_ui_files, header_parts, headers};
pub(crate) use self::ui_images::{UiImage, UiImages};

/// Source of `.datc64` table column layouts for a [`GameInstall`].
#[derive(Debug, Clone)]
pub enum SchemaSource {
    /// Use the vendored JSON schema shipped with `pob-data-gen` for the target game.
    Vendored,
    /// Use a custom schema directly (for synthetic-install tests).
    Custom(SpecSchema),
}

/// A local game install and the layouts of its tables.
#[derive(Debug, Clone)]
pub struct GameInstall {
    /// The `Content.ggpk` pack of the game, or the Steam folder that holds `Bundles2`.
    pub install: PathBuf,
    /// The pinned client build. Opening the install fails if the installed client differs.
    pub client_build: u32,
    /// Source of the `.datc64` table layouts.
    pub schema: SchemaSource,
}

/// The files and table layouts of an open game install.
pub(crate) struct OpenInstall {
    pub(crate) game: Game,
    pub(crate) files: GameFiles,
    pub(crate) schema: SpecSchema,
}

impl GameInstall {
    /// Creates a [`GameInstall`] that reads table layouts from the vendored JSON schema.
    #[must_use]
    pub const fn vendored(install: PathBuf, client_build: u32) -> Self {
        Self {
            install,
            client_build,
            schema: SchemaSource::Vendored,
        }
    }

    /// Creates a [`GameInstall`] with an explicit schema (used by synthetic-install tests).
    #[must_use]
    pub const fn with_schema(install: PathBuf, client_build: u32, schema: SpecSchema) -> Self {
        Self {
            install,
            client_build,
            schema: SchemaSource::Custom(schema),
        }
    }

    /// The install of the command-line arguments `<Content.ggpk or Steam folder> <client-build>`,
    /// using the vendored `.datc64` JSON schema.
    ///
    /// # Errors
    ///
    /// Returns an error if the client build is not a number.
    pub fn parse([install, client_build]: [&str; 2]) -> Result<Self, String> {
        let client_build = client_build
            .parse()
            .map_err(|err| format!("invalid client build '{client_build}': {err}"))?;
        Ok(Self::vendored(PathBuf::from(install), client_build))
    }

    /// Opens the install of `game` and loads its table layouts.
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
        let schema = match &self.schema {
            SchemaSource::Vendored => vendored_schema(game)?,
            SchemaSource::Custom(schema) => schema.clone(),
        };
        Ok(OpenInstall {
            game,
            files,
            schema,
        })
    }
}
