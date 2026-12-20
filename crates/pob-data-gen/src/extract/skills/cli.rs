//! Command-line handlers of the skill export.

use std::path::Path;

use pob_core::Game;
use serde_json::{Value, json};

use super::export_skill_files;
use super::rules::{StatMap, merge_stat_map};
use crate::assets::game_files::GameInstall;
use crate::extract::cli::{parity_summary, parse_game, read_pins};
use crate::extract::data_parity::skill_stat_map::{check_stat_map_parity, read_upstream_stat_map};
use crate::extract::data_parity::skills::{check_skills_parity, read_skills_table};
use crate::extract::pins::{ExtractedTable, game_pin};

/// Dispatches the skill export and parity commands.
pub(in crate::extract) fn dispatch_skills_cli(
    args: &[String],
) -> Option<Result<(Value, Option<String>), String>> {
    match args {
        [cmd, game, install, client_build, data_src, out_dir] if cmd == "export-skills" => {
            Some(parse_game(game).and_then(|game| {
                export(
                    game,
                    &GameInstall::parse([install, client_build])?,
                    [data_src, out_dir],
                )
            }))
        }
        [cmd, game, pins, install, data_src, out_dir] if cmd == "prepare-extracted-skills" => {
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
                export(game, &install, [data_src, out_dir])
            }))
        }
        [cmd, game, extracted, upstream, ledger, repo] if cmd == "data-parity-skills" => {
            Some(parse_game(game).and_then(|game| {
                let report = check_skills_parity(
                    game,
                    read_skills_table(extracted)?,
                    read_skills_table(upstream)?,
                    Path::new(ledger),
                    Path::new(repo),
                )?;
                Ok(parity_summary(&report))
            }))
        }
        [cmd, game, data_src, constants] if cmd == "merge-skill-stat-map" => {
            Some(parse_game(game).and_then(|game| {
                let summary = merge_stat_map(game, Path::new(data_src), Path::new(constants))?;
                Ok((summary, None))
            }))
        }
        [cmd, game, data_src, upstream, ledger, repo] if cmd == "data-parity-skill-stat-map" => {
            Some(parse_game(game).and_then(|game| {
                let report = check_stat_map_parity(
                    game,
                    StatMap::read(Path::new(data_src), game)?.value()?,
                    read_upstream_stat_map(Path::new(upstream))?,
                    Path::new(ledger),
                    Some(Path::new(repo)),
                )?;
                Ok(parity_summary(&report))
            }))
        }
        _ => None,
    }
}

fn export(
    game: Game,
    install: &GameInstall,
    [data_src, out_dir]: [&str; 2],
) -> Result<(Value, Option<String>), String> {
    let summary = export_skill_files(game, install, Path::new(data_src), Path::new(out_dir))?;
    Ok((json!(summary), None))
}
