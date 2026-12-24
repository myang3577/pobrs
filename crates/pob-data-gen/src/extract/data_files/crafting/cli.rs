//! CLI dispatch for `export-crafting`.

use std::path::Path;

use serde_json::Value;

use super::export_crafting;
use crate::extract::cli::parse_game;

fn run_export_crafting(game: &str, paths: [&str; 3]) -> Result<(Value, Option<String>), String> {
    let [pins, install, data_dir] = paths.map(Path::new);
    let summary = export_crafting(parse_game(game)?, pins, install, data_dir)?;
    let value =
        serde_json::to_value(&summary).map_err(|err| format!("failed to encode summary: {err}"))?;
    Ok((value, None))
}

/// Dispatches the crafting export.
pub(in crate::extract) fn dispatch_crafting_cli(
    args: &[String],
) -> Option<Result<(Value, Option<String>), String>> {
    match args {
        [cmd, game, pins, install, data_dir] if cmd == "export-crafting" => {
            Some(run_export_crafting(game, [pins, install, data_dir]))
        }
        _ => None,
    }
}
