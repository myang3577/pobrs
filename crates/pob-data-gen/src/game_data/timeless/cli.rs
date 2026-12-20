//! The timeless jewel table commands of `pob-data-gen`: `export-timeless` writes the tables into
//! the data folder, and `check-timeless` reports what an export would change.

use std::path::PathBuf;

use serde_json::Value;

use super::tables::{
    TimelessCheckConfig, TimelessExportConfig, TimelessTableSet, check_timeless_tables,
    export_timeless_tables, read_timeless_game_tables,
};
use crate::assets::game_files::GameInstall;

/// Runs a timeless jewel table command and returns its summary, or returns `None` if `args` is
/// not one.
#[must_use]
pub fn dispatch_timeless_cli(args: &[String]) -> Option<Result<Value, String>> {
    match args {
        [
            cmd,
            install,
            client_build,
            tree_json,
            game_data,
            out_dir,
            index_out,
        ] if cmd == "export-timeless" => Some(run_export_timeless(
            [install.as_str(), client_build],
            &TimelessExportConfig {
                tree_json: PathBuf::from(tree_json),
                game_data: PathBuf::from(game_data),
                out_dir: PathBuf::from(out_dir),
                index_out: Some(PathBuf::from(index_out)),
            },
        )),
        [
            cmd,
            install,
            client_build,
            tree_json,
            committed_dir,
            committed_data,
            scratch_dir,
        ] if cmd == "check-timeless" => Some(run_check_timeless(
            [install.as_str(), client_build],
            &TimelessCheckConfig {
                tree_json: PathBuf::from(tree_json),
                committed: TimelessTableSet {
                    tables: PathBuf::from(committed_dir),
                    game_data: PathBuf::from(committed_data),
                },
                scratch_dir: PathBuf::from(scratch_dir),
            },
        )),
        _ => None,
    }
}

fn to_json(summary: &impl serde::Serialize) -> Result<Value, String> {
    serde_json::to_value(summary).map_err(|err| format!("failed to encode summary: {err}"))
}

/// Runs `export-timeless <Content.ggpk or Steam folder> <client-build> <data.json>
/// <game-data.json> <out-dir> <out-index.json>`.
fn run_export_timeless(install: [&str; 2], config: &TimelessExportConfig) -> Result<Value, String> {
    let tables = read_timeless_game_tables(&GameInstall::parse(install)?)?;
    to_json(&export_timeless_tables(&tables, config)?)
}

/// Runs `check-timeless <Content.ggpk or Steam folder> <client-build> <data.json>
/// <committed-timeless-dir> <committed-game-data.json> <scratch-dir>`.
fn run_check_timeless(install: [&str; 2], config: &TimelessCheckConfig) -> Result<Value, String> {
    let tables = read_timeless_game_tables(&GameInstall::parse(install)?)?;
    to_json(&check_timeless_tables(&tables, config)?)
}
