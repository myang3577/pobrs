//! Summary of an imported build for the desktop UI.

use std::collections::BTreeMap;

use pob_app::BuildImport;
use pob_core::Game;

/// Stats shown in the build summary after an import.
const HEADLINE_STATS: [&str; 11] = [
    "Life",
    "Mana",
    "EnergyShield",
    "Spirit",
    "Armour",
    "Evasion",
    "FireResist",
    "ColdResist",
    "LightningResist",
    "ChaosResist",
    "TotalDPS",
];

/// Metadata and key stats of an imported build.
#[derive(Debug, Clone, PartialEq)]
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
    /// Headline stats that the calculation produced.
    pub stats: BTreeMap<String, f64>,
    /// Messages about input that the calculation could not use.
    pub warnings: Vec<String>,
}

impl From<BuildImport> for BuildImportSummary {
    fn from(import: BuildImport) -> Self {
        let evaluated = import.output.is_some();
        let (stats, warnings) = import.output.map_or_else(Default::default, |output| {
            let stats = HEADLINE_STATS
                .iter()
                .filter_map(|&name| {
                    output
                        .stat(name)
                        .filter(|value| value.is_finite())
                        .map(|value| (name.to_owned(), value))
                })
                .collect();
            (stats, output.warnings)
        });
        Self {
            game: import.summary.game,
            class_name: import.summary.class_name,
            ascend_class_name: import.summary.ascend_class_name,
            level: import.summary.level,
            evaluated,
            stats,
            warnings,
        }
    }
}
