//! Command-line handlers of the skill export.

use std::path::Path;

use serde_json::{Value, json};

use super::export_skill_files;
use crate::assets::game_files::GameInstall;
use crate::extract::cli::{parse_game, read_pins};
use crate::extract::pins::{ExtractedTable, game_pin};

/// Dispatches `export-skills` and `prepare-extracted-skills`.
pub(in crate::extract) fn dispatch_skills_cli(
    args: &[String],
) -> Option<Result<(Value, Option<String>), String>> {
    match args {
        [cmd, game, install, client_build, templates, out_dir] if cmd == "export-skills" => {
            Some(parse_game(game).and_then(|game| {
                let install = GameInstall::parse([install, client_build])?;
                let summary =
                    export_skill_files(game, &install, Path::new(templates), Path::new(out_dir))?;
                Ok((json!(summary), None))
            }))
        }
        [cmd, game, pins, install, templates, out_dir] if cmd == "prepare-extracted-skills" => {
            Some(parse_game(game).and_then(|game| {
                let pins = read_pins(pins)?;
                let pin = game_pin(&pins, game)?;
                let Some(client_build) = pin.extracted_build(ExtractedTable::Skills) else {
                    return Ok((
                        json!({ "game": game, "table": "skills", "source": "upstream" }),
                        None,
                    ));
                };
                let install = GameInstall::vendored(install.into(), client_build);
                let summary =
                    export_skill_files(game, &install, Path::new(templates), Path::new(out_dir))?;
                Ok((json!(summary), None))
            }))
        }
        _ => None,
    }
}
