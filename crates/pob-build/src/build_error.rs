//! Build errors.

use std::fmt;

use pob_core::Game;
use pob_core::build_xml::BuildXmlError;
use pob_core::codec::CodecError;
use pob_core::tree_url::TreeUrlError;

/// Reason a build operation failed.
#[derive(Debug)]
pub enum BuildError {
    /// The input is neither build XML nor a valid share code.
    ShareCode(CodecError),
    /// The build XML cannot be parsed.
    BuildXml(BuildXmlError),
    /// A passive skill tree URL cannot be encoded or decoded.
    TreeUrl(TreeUrlError),
    /// A game data file cannot be loaded.
    GameData(String),
    /// No data is loaded for the game of the build.
    GameDataNotLoaded(Game),
    /// The build and the loaded data belong to different games.
    GameMismatch {
        /// Game of the build.
        build: Game,
        /// Game of the loaded data.
        data_game: Game,
    },
    /// The passive tree version of the build is not loaded.
    UnknownTreeVersion {
        /// Game of the build.
        game: Game,
        /// Tree version that the build needs.
        version: String,
        /// Loaded tree versions of the game.
        available: Vec<String>,
    },
    /// The calculation engine rejected the build.
    Calc(String),
    /// The operation needs an active build, and none is imported.
    NoActiveBuild,
    /// An index or ID does not exist in the active build.
    NotFound(String),
    /// A value that the caller supplied cannot be used.
    InvalidInput(String),
    /// The saved builds directory cannot be read or written.
    Storage(String),
    /// The caller canceled the calculation with a [`crate::CancelToken`].
    Canceled,
    /// The build is for another game version than the live one, and the open did not convert it
    /// (upstream `buildMode:OpenConversionPopup`).
    OldGameVersion {
        /// Display name of the tree version that a conversion names, such as `3.30`.
        convert_to: String,
    },
}

impl fmt::Display for BuildError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ShareCode(err) => write!(f, "invalid share code: {err}"),
            Self::BuildXml(err) => write!(f, "invalid build XML: {err}"),
            Self::TreeUrl(err) => write!(f, "passive tree URL: {err}"),
            Self::GameData(message) => write!(f, "cannot load game data: {message}"),
            Self::GameDataNotLoaded(game) => write!(f, "no game data loaded for {game}"),
            Self::GameMismatch { build, data_game } => {
                write!(
                    f,
                    "cannot calculate a {build} build with {data_game} game data"
                )
            }
            Self::UnknownTreeVersion {
                game,
                version,
                available,
            } => write!(
                f,
                "{} passive tree {version} is not available (available: {})",
                game.display_name(),
                available.join(", ")
            ),
            Self::Calc(message) => write!(f, "calculation failed: {message}"),
            Self::NoActiveBuild => write!(f, "no build is imported"),
            Self::NotFound(what) => write!(f, "{what} not found in the active build"),
            Self::InvalidInput(message) => write!(f, "invalid input: {message}"),
            Self::Storage(message) => f.write_str(message),
            Self::Canceled => f.write_str("the calculation was canceled"),
            Self::OldGameVersion { convert_to } => write!(
                f,
                "this build targets a different game version; convert it to {convert_to} to open it"
            ),
        }
    }
}

impl std::error::Error for BuildError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::ShareCode(err) => Some(err),
            Self::BuildXml(err) => Some(err),
            Self::TreeUrl(err) => Some(err),
            _ => None,
        }
    }
}

impl From<BuildXmlError> for BuildError {
    fn from(err: BuildXmlError) -> Self {
        Self::BuildXml(err)
    }
}

impl From<TreeUrlError> for BuildError {
    fn from(err: TreeUrlError) -> Self {
        Self::TreeUrl(err)
    }
}
