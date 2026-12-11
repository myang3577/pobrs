//! Display lists of upstream: the rows of the stat sidebar (`Modules/BuildDisplayStats.lua`) and
//! the sections of the Calcs tab (`Modules/CalcSections.lua`).
//!
//! The JSON is produced by `tools/data-gen/export_display.sh` from pinned upstream `PoB` data. A
//! field that the app does not know is an error, so a sync of upstream shows it.

mod calc_section;
mod lua_function;
mod lua_parser;
mod number_format;
mod sidebar;
mod text;

use std::fs;
use std::path::Path;

use pob_core::Game;
use pob_core::mod_db::ModQuery;
use serde::Deserialize;

pub use calc_section::{
    CalcCell, CalcEntry, CalcRow, CalcSection, CalcSubSection, DisplayCondition,
};
pub use lua_function::{LuaArg, LuaFunction, LuaOutput, LuaValue};
pub use number_format::{NumberFormat, group_thousands};
pub use sidebar::{DisplayLine, DisplayNote, DisplayStat, StatSuffix, ValueScale};
pub use text::{CalcText, TextPart};

/// Display lists of one game.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DisplayData {
    /// Game the lists belong to.
    pub game: Game,
    /// Upstream commit of the export.
    pub upstream_commit: String,
    /// Sidebar lines of the player.
    pub sidebar: Vec<DisplayLine>,
    /// Sidebar lines of the minion of the main skill.
    pub minion_sidebar: Vec<DisplayLine>,
    /// Sections of the Calcs tab.
    pub calc_sections: Vec<CalcSection>,
}

impl DisplayData {
    /// Loads display lists from a JSON file.
    ///
    /// # Errors
    ///
    /// Returns a message if the file cannot be read or is invalid.
    pub fn from_path(path: &Path) -> Result<Self, String> {
        let bytes =
            fs::read(path).map_err(|err| format!("failed to read {}: {err}", path.display()))?;
        serde_json::from_slice(&bytes)
            .map_err(|err| format!("invalid display lists in {}: {err}", path.display()))
    }

    /// Every modifier query of the cells of the Calcs tab.
    pub fn mod_queries(&self) -> impl Iterator<Item = &ModQuery> {
        self.calc_sections
            .iter()
            .flat_map(|section| &section.sub_sections)
            .flat_map(|sub| &sub.rows)
            .flat_map(|row| &row.cells)
            .flat_map(|cell| &cell.entries)
            .filter_map(|entry| entry.mods.as_ref())
    }
}
