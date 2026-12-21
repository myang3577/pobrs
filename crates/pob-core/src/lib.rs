//! Shared domain-neutral primitives for Path of Exile 1 and Path of Exile 2.

pub mod breakdown;
pub mod build_xml;
pub mod calc_mode;
pub mod codec;
pub mod compare;
pub mod item;
pub mod mod_db;
pub mod mod_magnitude;
pub mod mod_parser;
pub mod mod_scalability;
pub mod skills;
pub mod tree_annotations;
pub mod tree_url;

pub use breakdown::{BreakdownComponent, BreakdownUnit, FullDpsPart, FullDpsSkillRow};
pub use calc_mode::{CalcLists, CalcMode, CalcPurpose, CalcRequest, CalcWarnings};
pub use skills::skill_state::{SkillState, set_unbounded_stat};
pub use tree_url::{
    DecodedAtlasCode, DecodedAtlasMaster, DecodedAtlasUrl, DecodedTreeUrl, TreeUrlError,
    decode_atlas_code, decode_atlas_url, decode_tree_url, encode_atlas_code, encode_atlas_url,
    encode_tree_url, find_atlas_code, find_atlas_link,
};

use std::fmt;
use std::str::FromStr;

use serde::{Deserialize, Serialize};

/// Prefix of the output stats of the minion of the main skill, for example `Minion.Life`. Upstream
/// keeps them in the `Minion` table of the output.
pub const MINION_STAT_PREFIX: &str = "Minion.";

/// Supported Path of Exile game variants.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Game {
    /// Path of Exile 1 (`PathOfBuilding`).
    Poe1,
    /// Path of Exile 2 (`PathOfBuilding-PoE2`).
    Poe2,
}

impl Game {
    /// Returns the canonical lowercase identifier for the game.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Poe1 => "poe1",
            Self::Poe2 => "poe2",
        }
    }

    /// Returns the human-readable display name for the game.
    #[must_use]
    pub const fn display_name(self) -> &'static str {
        match self {
            Self::Poe1 => "Path of Exile 1",
            Self::Poe2 => "Path of Exile 2",
        }
    }
}

impl fmt::Display for Game {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Error returned when parsing an unknown [`Game`] identifier.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParseGameError(String);

impl fmt::Display for ParseGameError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "unknown game identifier '{}': expected 'poe1' or 'poe2'",
            self.0
        )
    }
}

impl std::error::Error for ParseGameError {}

impl FromStr for Game {
    type Err = ParseGameError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.trim().to_ascii_lowercase().as_str() {
            "poe1" | "poe" | "1" => Ok(Self::Poe1),
            "poe2" | "2" => Ok(Self::Poe2),
            other => Err(ParseGameError(other.to_owned())),
        }
    }
}

/// Static metadata describing a game engine target.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GameInfo {
    /// The game variant.
    pub game: Game,
    /// The target passive skill tree version (for example, `3_30` or `0_5`).
    pub target_tree_version: String,
    /// Upstream repository identifier used as the calculation reference.
    pub upstream_repo: String,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_game_variants() {
        assert_eq!("poe1".parse::<Game>(), Ok(Game::Poe1));
        assert_eq!("POE2".parse::<Game>(), Ok(Game::Poe2));
        assert!("poe3".parse::<Game>().is_err());
    }

    #[test]
    fn formats_game_identifiers() {
        assert_eq!(Game::Poe1.to_string(), "poe1");
        assert_eq!(Game::Poe2.to_string(), "poe2");
        assert_eq!(Game::Poe1.display_name(), "Path of Exile 1");
        assert_eq!(Game::Poe2.display_name(), "Path of Exile 2");
    }
}
