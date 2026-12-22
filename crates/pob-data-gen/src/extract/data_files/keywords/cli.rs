//! Command-line handler for `export-keywords`.

use std::path::Path;

use serde_json::Value;

use super::export_keywords;
use crate::extract::cli::parse_game;

/// Dispatches `export-keywords <poe1|poe2> <pins.toml> <install> <out.json>`.
pub(in crate::extract) fn dispatch_keywords_cli(
    args: &[String],
) -> Option<Result<(Value, Option<String>), String>> {
    match args {
        [cmd, game, pins, install, out] if cmd == "export-keywords" => {
            Some(parse_game(game).and_then(|game| {
                let summary =
                    export_keywords(game, Path::new(pins), Path::new(install), Path::new(out))?;
                let value = serde_json::to_value(&summary)
                    .map_err(|err| format!("failed to encode summary: {err}"))?;
                Ok((value, None))
            }))
        }
        _ => None,
    }
}
