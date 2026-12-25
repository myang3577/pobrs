//! What a client patch changes in the exported data, and which new lines and stats the engine does
//! not support yet.

mod support;
mod tables;

use std::fmt::Write as _;
use std::path::PathBuf;

use pob_build::GameData;
use pob_core::Game;

use self::support::{unmapped_stats, unparsed_lines};
use self::tables::{Files, changed_tables, render_table};

/// Input of [`patch_report`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PatchReportOptions {
    /// Game to compare.
    pub game: Game,
    /// Data folder before the export. It needs only the files that the export can change.
    pub old: PathBuf,
    /// Complete data folder after the export.
    pub new: PathBuf,
}

/// Compares two exports of a game and renders the report as Markdown.
///
/// # Errors
///
/// Returns an error if a data file is missing or invalid.
pub fn patch_report(options: &PatchReportOptions) -> Result<String, String> {
    let game = options.game;
    let old = Files::read(game, &options.old)?;
    let new = Files::read(game, &options.new)?;
    let game_data = GameData::load_from_dir(game, &options.new).map_err(|err| err.to_string())?;

    let mut out = format!("# Patch report: {game}\n\n## Not supported yet\n");
    let lines = unparsed_lines(&old, &new, &game_data.mod_parser, &game_data.data);
    section(&mut out, "new modifier lines do not parse", &lines);
    let stats = unmapped_stats(&old, &new);
    section(&mut out, "new stats of skills have no mapping", &stats);

    out.push_str("\n## Changes\n");
    let tables = changed_tables(&old, &new);
    if tables.is_empty() {
        out.push_str("\nNone.\n");
    }
    for (name, changes) in &tables {
        render_table(&mut out, name, changes);
    }
    Ok(out)
}

/// New items, and those of them that the engine does not support.
struct Unsupported {
    new: usize,
    items: Vec<String>,
}

fn section(out: &mut String, title: &str, unsupported: &Unsupported) {
    let _ = writeln!(
        out,
        "\n### {} of {} {title}\n",
        unsupported.items.len(),
        unsupported.new
    );
    for item in &unsupported.items {
        let _ = writeln!(out, "- {item}");
    }
}
