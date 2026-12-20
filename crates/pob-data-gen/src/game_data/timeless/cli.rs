//! The timeless jewel commands of `pob-data-gen`: `export-legion` writes the Legion passives of a
//! game install into `legion.json`, `export-timeless` writes the tables into the data folder, and
//! `check-timeless` reports what an export would change.

use std::path::{Path, PathBuf};

use serde_json::{Value, json};

use super::json_text::json_text;
use super::tables::{
    TimelessCheckConfig, TimelessExportConfig, TimelessTableSet, check_timeless_tables,
    export_timeless_tables, read_timeless_game_tables,
};
use crate::assets::export::replace_file_atomic;
use crate::assets::game_files::GameInstall;
use crate::extract::cli::parse_game;
use crate::extract::extract_legion;
use crate::extract::tables::open_game_install;
use crate::rule_tables::encode_legion_source;

/// Runs a timeless jewel table command and returns its summary, or returns `None` if `args` is
/// not one.
#[must_use]
pub fn dispatch_timeless_cli(args: &[String]) -> Option<Result<Value, String>> {
    match args {
        [cmd, game, install, client_build, out_path] if cmd == "export-legion" => Some(
            run_export_legion(game, [install.as_str(), client_build], Path::new(out_path)),
        ),
        [
            cmd,
            install,
            client_build,
            tree_json,
            legion,
            game_data,
            out_dir,
            index_out,
        ] if cmd == "export-timeless" => Some(run_export_timeless(
            [install.as_str(), client_build],
            &TimelessExportConfig {
                tree_json: PathBuf::from(tree_json),
                game_data: PathBuf::from(game_data),
                legion: PathBuf::from(legion),
                out_dir: PathBuf::from(out_dir),
                index_out: Some(PathBuf::from(index_out)),
            },
        )),
        [
            cmd,
            install,
            client_build,
            tree_json,
            legion,
            committed_dir,
            committed_data,
            scratch_dir,
        ] if cmd == "check-timeless" => Some(run_check_timeless(
            [install.as_str(), client_build],
            &TimelessCheckConfig {
                tree_json: PathBuf::from(tree_json),
                legion: PathBuf::from(legion),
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

/// Runs `export-legion <poe1|poe2> <Content.ggpk or Steam folder> <client-build>
/// <out-legion.json>`: it writes `AlternatePassiveSkills` and `AlternatePassiveAdditions` of the
/// install in the layout of the committed `data-src/<game>/timeless/legion.json`.
fn run_export_legion(game: &str, install: [&str; 2], out_path: &Path) -> Result<Value, String> {
    let game = parse_game(game)?;
    let (files, schema) = open_game_install(game, &GameInstall::parse(install)?)?;
    let legion = extract_legion(game, &files, &schema)?;
    let summary = json!({
        "nodes": legion.nodes.len(),
        "additions": legion.additions.len(),
    });
    let mut value = Value::Object(encode_legion_source(legion)?);
    value.sort_all_objects();
    replace_file_atomic(out_path, &json_text(&value))?;
    Ok(summary)
}

/// Runs `export-timeless <Content.ggpk or Steam folder> <client-build> <data.json> <legion.json>
/// <game-data.json> <out-dir> <out-index.json>`.
fn run_export_timeless(install: [&str; 2], config: &TimelessExportConfig) -> Result<Value, String> {
    let tables = read_timeless_game_tables(&GameInstall::parse(install)?)?;
    to_json(&export_timeless_tables(&tables, config)?)
}

/// Runs `check-timeless <Content.ggpk or Steam folder> <client-build> <data.json> <legion.json>
/// <committed-timeless-dir> <committed-game-data.json> <scratch-dir>`.
fn run_check_timeless(install: [&str; 2], config: &TimelessCheckConfig) -> Result<Value, String> {
    let tables = read_timeless_game_tables(&GameInstall::parse(install)?)?;
    to_json(&check_timeless_tables(&tables, config)?)
}
