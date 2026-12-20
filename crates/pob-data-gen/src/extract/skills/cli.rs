//! Command-line handlers of the skill export.

use std::io::{self, Write};
use std::path::Path;

use pob_core::Game;
use serde::Serialize;
use serde_json::ser::Formatter;
use serde_json::{Serializer, Value, json};

use super::extract_skills;
use super::rules::{StatMap, merge_stat_map};
use crate::assets::export::replace_file_atomic;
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
        [cmd, game, install, client_build, data_src, output] if cmd == "export-skills" => {
            Some(parse_game(game).and_then(|game| {
                let install = GameInstall::parse([install, client_build])?.open(game)?;
                let table = extract_skills(&install, Path::new(data_src))?;
                write_json(Path::new(output), &table)?;
                Ok(summary(game, &table))
            }))
        }
        [cmd, game, pins, install, data_src, out_dir] if cmd == "prepare-extracted-skills" => {
            Some(parse_game(game).and_then(|game| {
                let pins = read_pins(pins)?;
                let pin = game_pin(&pins, game)?;
                let client_build = pin
                    .extracted_build(ExtractedTable::Skills)
                    .ok_or_else(|| format!("{game} has no skills extraction pin"))?;
                let install = GameInstall::vendored(install.into(), client_build).open(game)?;
                let table = extract_skills(&install, Path::new(data_src))?;
                let out_dir = Path::new(out_dir);
                std::fs::create_dir_all(out_dir)
                    .map_err(|err| format!("failed to create {}: {err}", out_dir.display()))?;
                write_json(&out_dir.join("gems.json"), &table.gems)?;
                write_json(&out_dir.join("skills.json"), &table.skills)?;
                write_json(&out_dir.join("skill-icons.json"), &table.skill_icons)?;
                Ok(summary(game, &table))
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

fn summary(game: Game, table: &super::encode::EncodedSkills) -> (Value, Option<String>) {
    (
        json!({
            "game": game,
            "gems": table.gems.len(),
            "skills": table.skills.len(),
            "skill_icons": table.skill_icons.len(),
        }),
        None,
    )
}

fn write_json(path: &Path, value: &impl Serialize) -> Result<(), String> {
    let mut text = String::from_utf8(json_bytes(value)?).map_err(|err| err.to_string())?;
    text.push('\n');
    replace_file_atomic(path, &text)
}

pub(super) fn json_bytes(value: &impl Serialize) -> Result<Vec<u8>, String> {
    let mut bytes = Vec::new();
    value
        .serialize(&mut Serializer::with_formatter(&mut bytes, SkillNumbers))
        .map_err(|err| err.to_string())?;
    Ok(bytes)
}

struct SkillNumbers;

impl Formatter for SkillNumbers {
    fn write_f64<W: Write + ?Sized>(&mut self, writer: &mut W, value: f64) -> io::Result<()> {
        // The upstream JSON encoder uses %.17g after reading the generated skill numbers.
        write!(writer, "{}", super::lua::format_number(value))
    }
}
