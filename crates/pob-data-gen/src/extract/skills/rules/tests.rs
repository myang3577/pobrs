//! The skill rules of the committed `data-src/` read, and the stat map builds the key of the
//! committed `data/`. The skill templates and the flag tables build the skills key only with the
//! game installs (`task data:parity`).

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use pob_core::Game;
use serde_json::Value;

use super::stat_map::StatMap;
use super::{GlobalTables, read_text};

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
        let lua = GlobalTables::read(&repo().join("data-src"), game)?.lua();
        assert!(lua.contains("\tSpell = 2,\n"), "{game}");
        assert!(lua.contains("\tMatchAll = 1073741824,\n"), "{game}");
    }
    let lua = GlobalTables::read(&repo().join("data-src"), Game::Poe2)?.lua();
    // `PoE` 2 flags use more than 32 bits.
    assert!(lua.contains("\tWeapon1H = 17179869184,\n"));
    Ok(())
}

const GLOBALS: &str =
    "[mod_flags]\nAttack = 1\n[keyword_flags]\nHit = 1\n[skill_types]\nArea = 1\nNOT = 2\n";

#[test]
fn a_missing_global_in_an_exported_skill_names_the_file_and_skill() -> Result<(), String> {
    use super::validate_references;

    let tables = GlobalTables::parse(GLOBALS)?;
    let path = Path::new("data-src/poe2/skills/sup_int.txt");
    let prefix = "-- SkillType.Ignored\n--[=[ ModFlag.Ignored ]=]\nskills[\"SupportExample\"] = {\n\
                  description = \"KeywordFlag.Ignored\",\n";
    validate_references(
        path,
        &format!("{prefix}requireSkillTypes = {{ SkillType.Area, SkillType[\"NOT\"] }},\n}}"),
        &tables,
        &mut BTreeSet::new(),
    )?;
    for (line, name) in [
        (
            "excludeSkillTypes = { SkillType.Area, SkillType.CreepingChill, SkillType.NOT },",
            "SkillType.CreepingChill",
        ),
        (
            "baseMods = { mod(\"Damage\", \"INC\", 10, ModFlag.Spell) },",
            "ModFlag.Spell",
        ),
        (
            "baseMods = { mod(\"Damage\", \"INC\", 10, 0, KeywordFlag.Fire) },",
            "KeywordFlag.Fire",
        ),
    ] {
        assert_eq!(
            validate_references(
                path,
                &format!("{prefix}{line}\n}}"),
                &tables,
                &mut BTreeSet::new()
            ),
            Err(format!(
                "{}: skill SupportExample: unknown {name}",
                path.display()
            ))
        );
    }
    Ok(())
}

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
fn a_duplicate_lua_skill_definition_names_the_file_and_skill() -> Result<(), String> {
    let tables = GlobalTables::parse(GLOBALS)?;
    let mut ids = BTreeSet::new();
    let lua = r#"skills["Fireball"] = {}"#;
    super::validate_references(Path::new("act_int.txt"), lua, &tables, &mut ids)?;
    assert_eq!(
        super::validate_references(Path::new("other.txt"), lua, &tables, &mut ids),
        Err("other.txt: duplicate skill id \"Fireball\"".to_owned())
    );
    Ok(())
}
