//! Command-line handlers of the skill export.

use std::fs;
use std::io::{self, Write};
use std::path::Path;

use pob_core::Game;
use serde::Serialize;
use serde_json::ser::Formatter;
use serde_json::{Serializer, Value, json};

use super::extract_skills;
use super::rules::StatMap;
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
                let skill_types = extract_active_skill_types(&install)?;
                let out_dir = Path::new(out_dir);
                fs::create_dir_all(out_dir)
                    .map_err(|err| format!("failed to create {}: {err}", out_dir.display()))?;
                write_json(&out_dir.join("gems.json"), &table.gems)?;
                write_json(&out_dir.join("skills.json"), &table.skills)?;
                write_json(&out_dir.join("skill-icons.json"), &table.skill_icons)?;
                write_json(&out_dir.join("skill-types.json"), &skill_types)?;
                Ok(summary(game, &table))
            }))
        }
        [cmd, game, pins, skill_json_dir, output] if cmd == "init-game-data" => {
            Some(parse_game(game).and_then(|game| {
                run_init_game_data(game, pins, Path::new(skill_json_dir), Path::new(output))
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

/// Extracts all `ActiveSkillType.Id` names in client row order.
fn extract_active_skill_types(
    install: &crate::assets::game_files::OpenInstall,
) -> Result<Vec<String>, String> {
    let table = crate::assets::game_files::read_table(install, "ActiveSkillType")?;
    table
        .rows()
        .map(|row| crate::extract::tables::col_str(row, "Id"))
        .collect()
}

/// Seeds a staged `GameDataBundle` JSON file from the pinned `upstream_commit` and the `gems.json`,
/// `skills.json`, and `skill-types.json` files produced by `prepare-extracted-skills`.
fn run_init_game_data(
    game: Game,
    pins_path: &str,
    skill_json_dir: &Path,
    out_path: &Path,
) -> Result<(Value, Option<String>), String> {
    let pins = read_pins(pins_path)?;
    let pin = game_pin(&pins, game)?;
    let gems_path = skill_json_dir.join("gems.json");
    let skills_path = skill_json_dir.join("skills.json");
    let skill_types_path = skill_json_dir.join("skill-types.json");
    let gems = fs::read_to_string(&gems_path)
        .map_err(|err| format!("failed to read {}: {err}", gems_path.display()))?;
    let skills = fs::read_to_string(&skills_path)
        .map_err(|err| format!("failed to read {}: {err}", skills_path.display()))?;
    let skill_types = fs::read_to_string(&skill_types_path)
        .map_err(|err| format!("failed to read {}: {err}", skill_types_path.display()))?;
    let game_json =
        serde_json::to_string(&game).map_err(|err| format!("failed to encode game: {err}"))?;
    let commit_json = serde_json::to_string(&pin.commit)
        .map_err(|err| format!("failed to encode upstream_commit: {err}"))?;
    let text = format!(
        "{{\"game\":{game_json},\"upstream_commit\":{commit_json},\n\
         \"gems\":{},\n\"skills\":{},\n\"skill_types\":{},\n\"uniques\":[],\n\"rares\":[]\n}}\n",
        gems.trim(),
        skills.trim(),
        skill_types.trim()
    );
    replace_file_atomic(out_path, &text)?;
    Ok((
        json!({
            "game": game,
            "upstream_commit": pin.commit,
        }),
        None,
    ))
}

#[cfg(test)]
mod tests {
    use pob_fixtures::DesktopFixture;

    use super::*;

    #[test]
    fn init_game_data_seeds_staged_bundle_from_pin_and_skills()
    -> Result<(), Box<dyn std::error::Error>> {
        let fixture = DesktopFixture::new("init_game_data")?;
        let root = fixture.root();
        let pins = root.join("upstream-pins.toml");
        fs::write(&pins, "[poe1]\ncommit = \"abc123\"\n")?;
        let skills_dir = root.join("skills");
        fs::create_dir_all(&skills_dir)?;
        fs::write(skills_dir.join("gems.json"), "[{\"id\":\"GemA\"}]\n")?;
        fs::write(skills_dir.join("skills.json"), "[{\"id\":\"SkillA\"}]\n")?;
        fs::write(
            skills_dir.join("skill-types.json"),
            "[\"Attack\",\"Spell\"]\n",
        )?;
        let out = root.join("game-data-poe1.json");

        let (summary, failure) = run_init_game_data(
            Game::Poe1,
            pins.to_str().ok_or("non-utf8 path")?,
            &skills_dir,
            &out,
        )?;
        assert!(failure.is_none());
        assert_eq!(
            summary,
            json!({ "game": "poe1", "upstream_commit": "abc123" })
        );
        let written: Value = serde_json::from_str(&fs::read_to_string(&out)?)?;
        assert_eq!(
            written,
            json!({
                "game": "poe1",
                "upstream_commit": "abc123",
                "gems": [{ "id": "GemA" }],
                "skills": [{ "id": "SkillA" }],
                "skill_types": ["Attack", "Spell"],
                "uniques": [],
                "rares": [],
            })
        );
        Ok(())
    }
}
