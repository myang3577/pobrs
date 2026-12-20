//! Command-line handlers for `minions` and `boss_skills` export and data parity.

use std::collections::{BTreeMap, HashSet};
use std::path::Path;

use pob_core::Game;
use serde::Deserialize;
use serde_json::{Value, json};

use super::source::read_json;
use super::{build_poe2_boss_skills, extract_minions, extract_poe1_boss_skills};
use crate::assets::game_files::GameInstall;
use crate::extract::cli::{parity_summary, parse_game, read_pins, replace_json_table};
use crate::extract::data_parity::monsters::{check_boss_skills_parity, check_minions_parity};
use crate::extract::pins::{ExtractedTable, game_pin};
use crate::game_data::{BossSkillDef, MinionDef};

/// Dispatches `merge-minions`, `merge-boss-skills`, `data-parity-minions`, and
/// `data-parity-boss-skills`.
pub(in crate::extract) fn dispatch_monsters_cli(
    args: &[String],
) -> Option<Result<(Value, Option<String>), String>> {
    match args {
        [cmd, game, pins, install, data_src, constants, bundle] if cmd == "merge-minions" => {
            Some(parse_game(game).and_then(|game| {
                merge_minions(
                    game,
                    pins,
                    install,
                    Path::new(data_src),
                    Path::new(constants),
                    Path::new(bundle),
                )
            }))
        }
        [cmd, game, pins, install, data_src, bundle] if cmd == "merge-boss-skills" => {
            Some(parse_game(game).and_then(|game| {
                merge_boss_skills(game, pins, install, Path::new(data_src), Path::new(bundle))
            }))
        }
        [
            cmd,
            game,
            install,
            client_build,
            data_src,
            constants,
            upstream,
            ledger,
            repo,
        ] if cmd == "data-parity-minions" => Some(parse_game(game).and_then(|game| {
            let install = GameInstall::parse([install, client_build])?;
            let upstream: BTreeMap<String, MinionDef> = read_json(Path::new(upstream))?;
            // The check compares every skill list with upstream, so the skills that upstream's
            // minions name stand in for the skill templates.
            let known_skills = upstream
                .values()
                .flat_map(|minion| minion.skill_list.iter().cloned())
                .collect();
            let extracted = extract_minions(
                game,
                &install,
                Path::new(data_src),
                Path::new(constants),
                &known_skills,
            )?;
            let report = check_minions_parity(
                game,
                &extracted,
                &upstream,
                Path::new(ledger),
                Some(Path::new(repo)),
            )?;
            Ok(parity_summary(&report))
        })),
        [
            cmd,
            game,
            install,
            client_build,
            data_src,
            upstream,
            ledger,
            repo,
        ] if cmd == "data-parity-boss-skills" => Some(parse_game(game).and_then(|game| {
            if game != Game::Poe1 {
                return Err("boss_skills game-file extraction applies to poe1 only".to_owned());
            }
            let install = GameInstall::parse([install, client_build])?;
            let extracted = extract_poe1_boss_skills(&install, Path::new(data_src))?;
            let upstream: BTreeMap<String, BossSkillDef> = read_json(Path::new(upstream))?;
            let report = check_boss_skills_parity(
                game,
                &extracted,
                &upstream,
                Path::new(ledger),
                Some(Path::new(repo)),
            )?;
            Ok(parity_summary(&report))
        })),
        _ => None,
    }
}

fn merge_minions(
    game: Game,
    pins_path: &str,
    install: &str,
    data_src: &Path,
    constants_path: &Path,
    bundle: &Path,
) -> Result<(Value, Option<String>), String> {
    let pins = read_pins(pins_path)?;
    let pin = game_pin(&pins, game)?;
    let Some(client_build) = pin.extracted_build(ExtractedTable::Minions) else {
        return Ok((
            json!({ "game": game, "table": "minions", "source": "upstream" }),
            None,
        ));
    };
    let install = GameInstall::vendored(install.into(), client_build);
    let minions = extract_minions(
        game,
        &install,
        data_src,
        constants_path,
        &bundle_skill_ids(bundle)?,
    )?;
    replace_json_table(bundle, ExtractedTable::Minions.as_str(), &minions)?;
    Ok((
        json!({
            "game": game,
            "table": "minions",
            "source": "client",
            "client_build": client_build,
            "minion_count": minions.len(),
        }),
        None,
    ))
}

/// Reads the ids of the `skills` of `bundle`, which include the skills that the skill templates
/// define by hand.
fn bundle_skill_ids(bundle: &Path) -> Result<HashSet<String>, String> {
    #[derive(Deserialize)]
    struct Bundle {
        skills: Vec<Skill>,
    }
    #[derive(Deserialize)]
    struct Skill {
        id: String,
    }
    let parsed: Bundle = read_json(bundle)?;
    Ok(parsed.skills.into_iter().map(|skill| skill.id).collect())
}

fn merge_boss_skills(
    game: Game,
    pins_path: &str,
    install: &str,
    data_src: &Path,
    bundle: &Path,
) -> Result<(Value, Option<String>), String> {
    match game {
        Game::Poe1 => {
            let pins = read_pins(pins_path)?;
            let pin = game_pin(&pins, game)?;
            let Some(client_build) = pin.extracted_build(ExtractedTable::BossSkills) else {
                return Ok((
                    json!({ "game": game, "table": "boss_skills", "source": "upstream" }),
                    None,
                ));
            };
            let install = GameInstall::vendored(install.into(), client_build);
            let boss_skills = extract_poe1_boss_skills(&install, data_src)?;
            replace_json_table(bundle, ExtractedTable::BossSkills.as_str(), &boss_skills)?;
            Ok((
                json!({
                    "game": game,
                    "table": "boss_skills",
                    "source": "client",
                    "client_build": client_build,
                    "boss_skill_count": boss_skills.len(),
                }),
                None,
            ))
        }
        Game::Poe2 => {
            let boss_skills = build_poe2_boss_skills(data_src)?;
            replace_json_table(bundle, ExtractedTable::BossSkills.as_str(), &boss_skills)?;
            Ok((
                json!({
                    "game": game,
                    "table": "boss_skills",
                    "source": "data-src",
                    "boss_skill_count": boss_skills.len(),
                }),
                None,
            ))
        }
    }
}
