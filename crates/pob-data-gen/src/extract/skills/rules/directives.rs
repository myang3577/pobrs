//! Validates directive arguments before the export applies them to a skill.

use std::collections::BTreeSet;
use std::path::Path;

use pob_core::Game;

use super::GlobalTables;
use crate::extract::skills::lua::{directive, skill_args};

const POE1_FLAGS: &[&str] = &[
    "arcane",
    "area",
    "attack",
    "aura",
    "ballista",
    "bounce",
    "brand",
    "buff",
    "cast",
    "chaining",
    "chains",
    "channelling",
    "channelRelease",
    "chaos",
    "cooldown",
    "corpse",
    "curse",
    "dotFromAttack",
    "duration",
    "forceInstant",
    "forceMainHand",
    "forceSourceWeapon",
    "golem",
    "guaranteedChill",
    "hex",
    "hit",
    "mark",
    "melee",
    "mine",
    "minion",
    "movement",
    "nova",
    "pact",
    "permanentMinion",
    "physical",
    "projectile",
    "shieldAttack",
    "slam",
    "spectre",
    "spell",
    "totem",
    "trap",
    "travel",
    "triggerable",
    "vaal",
    "warcry",
];

const POE2_FLAGS: &[&str] = &[
    "area",
    "attack",
    "aura",
    "auto",
    "buff",
    "cast",
    "chaining",
    "channelRelease",
    "duration",
    "fakeHit",
    "hit",
    "melee",
    "minion",
    "projectile",
    "spectre",
    "spell",
    "summonBeast",
    "totem",
    "warcry",
];

const MOD_OPTIONS: &[&str] = &["noBaseFlags", "noBaseMods", "noLevels", "noStats"];

pub(in crate::extract::skills) fn validate_directives(
    game: Game,
    path: &Path,
    text: &str,
    globals: &GlobalTables,
) -> Result<(), String> {
    let mut skill = "<before first #skill>";
    let mut sets = BTreeSet::new();
    for (line, (name, args)) in text
        .lines()
        .enumerate()
        .filter_map(|(line, text)| directive(text).map(|parsed| (line, parsed)))
    {
        let checked = match name {
            "skill" => {
                let (id, _) = skill_args(args);
                skill = id;
                sets.clear();
                check_id(id)
            }
            "set" => check_id(args).and_then(|()| {
                sets.insert(args)
                    .then_some(())
                    .ok_or_else(|| format!("duplicate id {args:?}"))
            }),
            "noGem" | "skillEnd" | "hideFromSideBar" => {
                if args.trim().is_empty() {
                    Ok(())
                } else {
                    Err(format!("unexpected arguments {args:?}"))
                }
            }
            "from" => {
                if matches!(args, "Item" | "item" | "tree") {
                    Ok(())
                } else {
                    Err(format!("unknown source {args:?}"))
                }
            }
            "minionList" => check_words(args, check_id),
            "addSkillTypes" => check_words(args, |name| {
                globals
                    .contains("SkillType", name)
                    .then_some(())
                    .ok_or_else(|| format!("unknown SkillType.{name}"))
            }),
            "flags" => check_words(args, |token| check_flag(game, token)),
            "mods" => check_words(args, |option| {
                (MOD_OPTIONS.contains(&option)
                    || (game == Game::Poe1 && option == "noQualityStats"))
                    .then_some(())
                    .ok_or_else(|| format!("unknown option {option:?}"))
            }),
            "baseMod" if args.trim().is_empty() => Err("missing modifier".to_owned()),
            _ => Ok(()),
        };
        checked.map_err(|err| {
            format!(
                "{}:{}: skill {skill}, #{name}: {err}",
                path.display(),
                line + 1
            )
        })?;
    }
    Ok(())
}

fn check_id(id: &str) -> Result<(), String> {
    if !id.is_empty()
        && id
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'_')
    {
        Ok(())
    } else {
        Err(format!("invalid id {id:?}"))
    }
}

fn check_words(args: &str, check: impl Fn(&str) -> Result<(), String>) -> Result<(), String> {
    let mut seen = BTreeSet::new();
    for token in args.split_ascii_whitespace() {
        check(token)?;
        let name = token.trim_start_matches('-').trim_end_matches("=false");
        if !seen.insert(name) {
            return Err(format!("duplicate name {name:?}"));
        }
    }
    Ok(())
}

fn check_flag(game: Game, token: &str) -> Result<(), String> {
    let flags = match game {
        Game::Poe1 => POE1_FLAGS,
        Game::Poe2 => POE2_FLAGS,
    };
    let name = if game == Game::Poe2 && token != "auto" {
        token
            .strip_prefix('-')
            .or_else(|| token.strip_suffix("=false"))
            .unwrap_or(token)
    } else {
        token
    };
    if !flags.contains(&name) || (name == "auto" && token != name) {
        return Err(format!("unknown or malformed flag {token:?}"));
    }
    Ok(())
}
