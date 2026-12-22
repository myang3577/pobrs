//! Summary of an imported build for the desktop UI.

use pob_build::BuildImport;
use pob_core::Game;

/// Metadata of an imported build.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BuildImportSummary {
    /// Game of the build. The active game switches to it.
    pub game: Game,
    /// Class name.
    pub class_name: Option<String>,
    /// Ascendancy name.
    pub ascend_class_name: Option<String>,
    /// Character level.
    pub level: u32,
    /// Whether the build was calculated. `false` when no game data is loaded for the game.
    pub evaluated: bool,
    /// What the import could not take from the input.
    pub warnings: Vec<String>,
}

impl From<BuildImport> for BuildImportSummary {
    fn from(import: BuildImport) -> Self {
        Self {
            game: import.summary.game,
            class_name: import.summary.class_name,
            ascend_class_name: import.summary.ascend_class_name,
            level: import.summary.level,
            evaluated: import.output.is_some(),
            warnings: import.warnings,
        }
    }
}
