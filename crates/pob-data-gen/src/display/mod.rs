//! Display lists of upstream: the rows of the stat sidebar (`Modules/BuildDisplayStats.lua`) and
//! the sections of the Calcs tab (`Modules/CalcSections.lua`).
//!
//! `pob-data-gen export-display` writes the JSON from `data-src/<game>/display.json`, which pobrs
//! owns. A field that the app does not know is an error, so a sync of upstream shows it.

mod calc_section;
mod lua_function;
mod lua_parser;
mod lua_types;
mod number_format;
mod sidebar;
mod text;

use std::fs;
use std::path::Path;

use pob_core::Game;
use pob_core::mod_db::ModQuery;
use serde::de::Error as _;
use serde::{Deserialize, Deserializer};

pub use calc_section::{
    CalcCell, CalcEntry, CalcRow, CalcSection, CalcSubSection, DisplayCondition,
};
pub use lua_function::{LuaOutput, LuaValue, OutputCondition, StatCondition, StatText};
pub use number_format::NumberFormat;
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
    #[serde(deserialize_with = "required_list")]
    pub sidebar: Vec<DisplayLine>,
    /// Sidebar lines of the minion of the main skill.
    #[serde(deserialize_with = "required_list")]
    pub minion_sidebar: Vec<DisplayLine>,
    /// Output names that a save writes as `<PlayerStat>` after the sidebar stats
    /// (`extraSaveStats`).
    #[serde(deserialize_with = "required_list")]
    pub extra_save_stats: Vec<String>,
    /// Sections of the Calcs tab.
    #[serde(deserialize_with = "required_list")]
    pub calc_sections: Vec<CalcSection>,
}

/// Reads a list that is not empty.
fn required_list<'de, D, T>(deserializer: D) -> Result<Vec<T>, D::Error>
where
    D: Deserializer<'de>,
    T: Deserialize<'de>,
{
    let list = Vec::deserialize(deserializer)?;
    if list.is_empty() {
        return Err(D::Error::invalid_length(0, &"a list that is not empty"));
    }
    Ok(list)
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

    /// Every modifier query of the cells of the Calcs tab and of the sidebar stats.
    pub fn mod_queries(&self) -> impl Iterator<Item = &ModQuery> {
        let cells = self
            .calc_sections
            .iter()
            .flat_map(|section| &section.sub_sections)
            .flat_map(|sub| &sub.rows)
            .flat_map(|row| &row.cells)
            .flat_map(|cell| &cell.entries)
            .filter_map(|entry| entry.mods.as_ref());
        let stats = self
            .sidebar
            .iter()
            .chain(&self.minion_sidebar)
            .filter_map(|line| match line {
                DisplayLine::Stat(stat) => stat.mods.as_ref(),
                _ => None,
            });
        cells.chain(stats)
    }
}

#[cfg(test)]
mod tests {
    use serde_json::{Value, json};

    use super::*;

    /// The error of display lists.
    fn error_of(lists: Value) -> Option<String> {
        serde_json::from_value::<DisplayData>(lists)
            .err()
            .map(|err| err.to_string())
    }

    /// Display lists with the JSON `cell` in a section of the Calcs tab.
    fn lists(cell: &Value) -> Value {
        let line = json!({ "stat": { "stat": "Life", "label": "Life", "fmt": "d" } });
        json!({
            "game": "poe1", "upstream_commit": "test",
            "sidebar": [line], "minion_sidebar": [line], "extra_save_stats": ["PowerCharges"],
            "calc_sections": [{
                "id": "Life", "width": 1, "group": 2, "color": "LIFE",
                "sub_sections": [{
                    "label": "Life", "default_collapsed": false,
                    "rows": [{ "label": "Total", "cells": [cell] }],
                }],
            }],
        })
    }

    fn modifiers() -> Value {
        json!({ "mod_name": ["Life"], "mod_type": "INC", "cfg": "skill", "gear_only": false, "skip_side_bar_index": false })
    }

    #[test]
    fn every_list_is_required() {
        let cell = json!({ "format": "{0:output:Life}", "entries": [] });
        assert_eq!(error_of(lists(&cell)), None);
        for name in [
            "sidebar",
            "minion_sidebar",
            "extra_save_stats",
            "calc_sections",
        ] {
            let mut empty = lists(&cell);
            empty[name] = json!([]);
            assert!(error_of(empty).is_some(), "{name}");
            let mut missing = lists(&cell);
            missing[name] = Value::Null;
            assert!(error_of(missing).is_some(), "{name}");
        }
        let mut no_parts = lists(&cell);
        no_parts["calc_sections"][0]["sub_sections"] = json!([]);
        assert!(error_of(no_parts).is_some());
        let mut no_cells = lists(&cell);
        no_cells["calc_sections"][0]["sub_sections"][0]["rows"][0]["cells"] = json!([]);
        assert!(error_of(no_cells).is_some());
    }

    #[test]
    fn a_text_names_modifiers_of_its_cell() {
        let cell = |format: &str| json!({ "format": format, "entries": [modifiers(), { "breakdown": "Life", "gear_only": false, "skip_side_bar_index": false }] });
        assert_eq!(error_of(lists(&cell("{0:mod:1}%"))), None);
        // The second entry has no modifiers, and there is no third entry.
        for format in ["{0:mod:2}%", "{0:mod:1,3}%"] {
            assert!(error_of(lists(&cell(format))).is_some(), "{format}");
        }
        let mut summary = lists(&cell("{0:mod:1}%"));
        summary["calc_sections"][0]["sub_sections"][0]["extra"] = json!("{0:mod:1}%");
        assert!(error_of(summary).is_some());
    }

    #[test]
    fn an_entry_names_what_it_shows() {
        let cell = |entry: &Value| lists(&json!({ "format": "x", "entries": [entry] }));
        assert_eq!(error_of(cell(&modifiers())), None);
        for (field, value) in [
            ("cfg", json!("unknown")),
            ("mod_name", json!([])),
            ("mod_name", Value::Null),
            ("gear_only", Value::Null),
            ("skip_side_bar_index", Value::Null),
        ] {
            let mut entry = modifiers();
            entry[field] = value;
            assert!(error_of(cell(&entry)).is_some(), "{entry}");
        }
    }

    #[test]
    fn single_element_mod_name_list_preserves_is_list_flag() -> Result<(), serde_json::Error> {
        let single_list = json!({
            "mod_name": ["GemLevel"],
            "mod_name_is_list": true,
            "gear_only": false,
            "skip_side_bar_index": false
        });
        let single_str =
            json!({ "mod_name": ["Life"], "gear_only": false, "skip_side_bar_index": false });
        let parsed: DisplayData = serde_json::from_value(lists(&json!({
            "format": "x",
            "entries": [single_list, single_str],
        })))?;
        let entries = &parsed.calc_sections[0].sub_sections[0].rows[0].cells[0].entries;
        assert_eq!(entries[0].mods.as_ref().map(|q| q.is_list), Some(true));
        assert_eq!(entries[1].mods.as_ref().map(|q| q.is_list), Some(false));
        Ok(())
    }
}
