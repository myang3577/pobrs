//! The skill rules of the committed `data-src/` read, and the stat map builds the key of the
//! committed `data/`. The skill templates and the flag tables build the skills key only with the
//! game installs (`task data:parity`).

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use pob_core::Game;
use serde_json::Value;

use super::stat_map::StatMap;
use super::{GlobalTables, WithoutTemplate, read_text};

fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

#[test]
fn the_stat_map_of_data_src_is_the_committed_key() -> Result<(), String> {
    for game in [Game::Poe1, Game::Poe2] {
        let path = repo().join(format!("data/constants-{game}.json"));
        let constants: Value =
            serde_json::from_str(&read_text(&path)?).map_err(|err| err.to_string())?;
        let map = StatMap::read(&repo().join("data-src"), game)?.value()?;
        assert_eq!(Value::from_iter(map), constants["skill_stat_map"], "{game}");
    }
    Ok(())
}

#[test]
fn the_flag_tables_of_data_src_have_the_values_of_upstream() -> Result<(), String> {
    for game in [Game::Poe1, Game::Poe2] {
        let tables = GlobalTables::read(&repo().join("data-src"), game)?;
        assert_eq!(
            tables.reference("ModFlag", "Spell")?.number()?.to_bits(),
            2.0_f64.to_bits(),
            "{game}"
        );
        assert_eq!(
            tables
                .reference("KeywordFlag", "MatchAll")?
                .number()?
                .to_bits(),
            1_073_741_824.0_f64.to_bits(),
            "{game}"
        );
    }
    let poe2 = GlobalTables::read(&repo().join("data-src"), Game::Poe2)?;
    assert_eq!(
        poe2.reference("ModFlag", "Weapon1H")?.number()?.to_bits(),
        17_179_869_184.0_f64.to_bits()
    );
    Ok(())
}

const GLOBALS: &str =
    "[mod_flags]\nAttack = 1\n[keyword_flags]\nHit = 1\n[skill_types]\nArea = 1\nNOT = 2\n";

#[test]
fn malformed_template_arguments_name_the_file_and_entry() -> Result<(), String> {
    use super::validate_directives;

    let tables = GlobalTables::parse(GLOBALS)?;
    let path = Path::new("data-src/poe2/skills/act_int.txt");
    for (template, problem) in [
        (
            "#skill Fireball\n#flags hit=true",
            "#flags: unknown or malformed flag",
        ),
        ("#skill Fireball\n#flags hit -hit", "#flags: duplicate name"),
        (
            "#skill Fireball\n#flags duratoin",
            "#flags: unknown or malformed flag",
        ),
        ("#skill Fireball\n#mods noLevel", "#mods: unknown option"),
        (
            "#skill Fireball\n#set Main\n#set Main",
            "#set: duplicate id",
        ),
        (
            "#skill Fireball\n#addSkillTypes Aura",
            "#addSkillTypes: unknown SkillType.Aura",
        ),
    ] {
        let error = validate_directives(Game::Poe2, path, template, &tables)
            .err()
            .ok_or_else(|| format!("accepted template {template:?}"))?;
        assert!(
            error.starts_with("data-src/poe2/skills/act_int.txt:"),
            "{error}"
        );
        assert!(
            error.contains(&format!("skill Fireball, {problem}")),
            "{error}"
        );
    }
    Ok(())
}

#[test]
fn malformed_global_tables_report_the_table_or_entry() -> Result<(), String> {
    for (text, entry) in [
        (
            GLOBALS.replace("[mod_flags]", "[other_flags]"),
            "other_flags",
        ),
        (
            GLOBALS.replace("Attack = 1", "Attack = 1\nAttack = 2"),
            "Attack",
        ),
        (GLOBALS.replace("Attack = 1", "Attack = \"one\""), "Attack"),
        (GLOBALS.replace("Attack = 1", "return = 1"), "return"),
    ] {
        let error = GlobalTables::parse(&text)
            .err()
            .ok_or("accepted malformed global table")?;
        assert!(error.contains(entry), "{error}");
    }
    Ok(())
}

#[test]
fn the_list_of_gems_without_a_template_must_match_the_client() -> Result<(), String> {
    let list = WithoutTemplate::parse(
        "[gems]\nOld = \"Old Gem\"\nPlaytest = \"Playtest Slam\"\n[additional_skills]\nCommand = \"Archer\"\n",
    )?;
    let client = |ids: &[&str]| -> BTreeMap<String, String> {
        ids.iter()
            .map(|id| ((*id).to_owned(), format!("{id} Gem")))
            .collect()
    };
    list.check(&client(&["Old", "Playtest"]), &client(&["Command"]))?;
    let err = list
        .check(
            &client(&["New", "Playtest"]),
            &client(&["Command", "Runes"]),
        )
        .err()
        .unwrap_or_default();
    assert!(
        err.contains("add a #skill, or list them):\n  New = \"New Gem\""),
        "{err}"
    );
    assert!(
        err.contains("[additional_skills] entries without a skill template"),
        "{err}"
    );
    assert!(err.contains("Runes = \"Runes Gem\""), "{err}");
    assert!(!err.contains("Command"), "{err}");
    assert!(err.contains("(remove them):\n  Old = \"Old Gem\""), "{err}");
    assert!(!err.contains("Playtest"), "{err}");
    for game in [Game::Poe1, Game::Poe2] {
        WithoutTemplate::read(&repo().join("data-src"), game)?;
    }
    Ok(())
}
