//! Command-line handler for `export-reference`.

use std::path::Path;

use serde_json::Value;

use super::export_reference;
use crate::extract::cli::parse_game;

/// Dispatches `export-reference <poe1|poe2> <pins.toml> <install> <data dir>`.
pub(in crate::extract) fn dispatch_reference_cli(
    args: &[String],
) -> Option<Result<(Value, Option<String>), String>> {
    match args {
        [cmd, game, pins, install, out] if cmd == "export-reference" => {
            Some(parse_game(game).and_then(|game| {
                let summary =
                    export_reference(game, Path::new(pins), Path::new(install), Path::new(out))?;
                Ok((summary, None))
            }))
        }
        _ => None,
    }
}
