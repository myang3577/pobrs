//! Integration tests for the game constants loader and lookup helpers.

use std::fs;
use std::path::{Path, PathBuf};

use pob_core::Game;
use pob_core::mod_db::{ModType, StoreState};
use pob_data_gen::constants::{
    GameConstants, HighPrecisionMod, MonsterTable, SkillStatMapping, register_high_precision_mods,
};
use pob_fixtures::DesktopFixture;
use serde_json::{Value, json};

type TestResult = Result<(), Box<dyn std::error::Error>>;

fn constants_path(dir: &Path, name: &str) -> PathBuf {
    dir.join(format!("constants-loader-{name}.json"))
}

/// Returns the message of loading `json` as the constants of `game`, if the load fails.
fn load_error(
    dir: &Path,
    game: Game,
    name: &str,
    json: &Value,
) -> Result<Option<String>, std::io::Error> {
    let path = constants_path(dir, &format!("{game}-{name}"));
    fs::write(&path, json.to_string())?;
    Ok(GameConstants::from_path(game, &path).err())
}

/// The JSON of complete constants of `game`.
fn complete(dir: &Path, game: Game) -> Result<Value, Box<dyn std::error::Error>> {
    let dir = dir.join(format!("constants-{game}"));
    fs::create_dir_all(&dir)?;
    pob_fixtures::write_data_files(game, &dir)?;
    let text = fs::read_to_string(dir.join(format!("constants-{game}.json")))?;
    Ok(serde_json::from_str(&text)?)
}

#[test]
fn every_constant_is_required() -> TestResult {
    let temp = DesktopFixture::new("constants_required")?;
    let dir = temp.root();
    for game in [Game::Poe1, Game::Poe2] {
        let complete = complete(dir, game)?;
        assert_eq!(load_error(dir, game, "complete", &complete)?, None);
        for (section, entries) in complete.as_object().ok_or("not an object")? {
            let mut partial = complete.clone();
            partial
                .as_object_mut()
                .ok_or("not an object")?
                .remove(section);
            let message = load_error(dir, game, "section", &partial)?.unwrap_or_default();
            assert!(message.contains(section), "{game} {section}: {message}");
            // `skill_stat_map` and `totem_life_mult` are keyed by data-driven table rows, not
            // fixed struct fields: the section itself is required, while any single row can be
            // absent.
            if matches!(section.as_str(), "skill_stat_map" | "totem_life_mult") {
                continue;
            }
            for name in entries.as_object().into_iter().flat_map(|map| map.keys()) {
                let mut partial = complete.clone();
                partial[section]
                    .as_object_mut()
                    .ok_or("not an object")?
                    .remove(name);
                let message = load_error(dir, game, "name", &partial)?.unwrap_or_default();
                assert!(message.contains(name), "{game} {section}/{name}: {message}");
            }
        }
    }
    Ok(())
}

#[test]
fn rejects_unreadable_and_malformed_files() -> TestResult {
    let temp = DesktopFixture::new("constants_malformed")?;
    let dir = temp.root();
    let missing = GameConstants::from_path(Game::Poe1, &constants_path(dir, "missing"));
    assert!(
        missing
            .err()
            .is_some_and(|e| e.contains("failed to read") && e.contains("missing.json"))
    );
    let malformed = constants_path(dir, "malformed");
    fs::write(&malformed, "{")?;
    let err = GameConstants::from_path(Game::Poe1, &malformed)
        .err()
        .unwrap_or_default();
    assert!(err.contains("invalid constants in"), "{err}");

    let mut other_game = complete(dir, Game::Poe1)?;
    other_game["game"] = json!("poe2");
    let err = load_error(dir, Game::Poe1, "other-game", &other_game)?.unwrap_or_default();
    assert!(
        err.contains("contains poe2 constants, not poe1 constants"),
        "{err}"
    );

    let mut empty_table = complete(dir, Game::Poe2)?;
    empty_table["monster_tables"]["monsterArmourTable"] = json!([]);
    let err = load_error(dir, Game::Poe2, "empty-table", &empty_table)?.unwrap_or_default();
    assert!(err.contains("a monster table is empty"), "{err}");

    let mut bad_mod_type = complete(dir, Game::Poe2)?;
    bad_mod_type["high_precision_mods"] =
        json!([{"name": "Odd", "mod_type": "WEIRD", "precision": 1}]);
    let err = load_error(dir, Game::Poe2, "mod-type", &bad_mod_type)?.unwrap_or_default();
    assert!(err.contains("unknown mod type WEIRD on Odd"), "{err}");
    Ok(())
}

#[test]
fn monster_table_clamps_levels() -> TestResult {
    let table = MonsterTable::try_from(vec![22.0, 26.0, 31.0])?;
    assert_eq!(table.at_level(1), 22.0);
    assert_eq!(table.at_level(2), 26.0);
    assert_eq!(table.at_level(3), 31.0);
    // Level 0 clamps up to level 1. Levels past the end clamp to the last entry.
    assert_eq!(table.at_level(0), 22.0);
    assert_eq!(table.at_level(100), 31.0);
    assert_eq!(table.at_level(u32::MAX), 31.0);

    let flat = MonsterTable::try_from(vec![5.0])?;
    assert_eq!(flat.at_level(1), 5.0);
    assert_eq!(flat.at_level(50), 5.0);
    Ok(())
}

/// Upstream `data.goldRespecPrices` at levels 1, 50, and 100.
#[test]
fn gold_respec_price_is_the_upstream_price_of_the_level() -> TestResult {
    let temp = DesktopFixture::new("constants_gold")?;
    let dir = temp.root();
    for (game, prices) in [
        (Game::Poe1, [4, 267, 29_119]),
        (Game::Poe2, [15, 1089, 10_129]),
    ] {
        let path = constants_path(dir, &format!("{game}-gold"));
        fs::write(&path, complete(dir, game)?.to_string())?;
        let constants = GameConstants::from_path(game, &path)?;
        let actual = [1, 50, 100].map(|level| constants.gold_respec_price(level));
        assert_eq!(actual, prices, "{game}");
        // Levels outside the table use its nearest end.
        assert_eq!(constants.gold_respec_price(0), prices[0], "{game}");
        assert_eq!(constants.gold_respec_price(101), prices[2], "{game}");
    }
    Ok(())
}

fn mapping(json: Value) -> Result<SkillStatMapping, serde_json::Error> {
    serde_json::from_value(json)
}

#[test]
fn skill_stat_mapping_holds_mod_templates() -> TestResult {
    let duration = mapping(json!({
        "mods": [{"name": "SkillData", "mod_type": "LIST", "value": {"key": "duration"},
                  "flags": 0, "keyword_flags": 0, "tags": []}],
        "groups": [], "div": 1000, "mult": null, "value": null, "base": null, "skill_flag": null
    }))?;
    assert_eq!(duration.div, Some(1000.0));
    assert_eq!(duration.scaled_value(5000.0), 5.0);
    assert_eq!(duration.mods[0].name, "SkillData");
    assert_eq!(duration.mods[0].value, json!({"key": "duration"}));

    let per_int = mapping(json!({
        "mods": [{"name": "Damage", "mod_type": "INC", "value": null, "flags": 2,
                  "keyword_flags": 131_072,
                  "tags": [{"type": "PerStat", "stat": "Int", "div": 10}]}],
        "groups": [], "div": null, "mult": null, "value": null, "base": null, "skill_flag": null
    }))?;
    let template = &per_int.mods[0];
    assert_eq!(template.mod_type, "INC");
    assert_eq!((template.flags, template.keyword_flags), (2, 131_072));
    let tag = &template.tags[0];
    assert_eq!(tag.tag_type, "PerStat");
    assert_eq!(tag.fields.get("stat"), Some(&json!("Int")));
    assert_eq!(tag.fields.get("div"), Some(&json!(10)));
    assert_eq!(per_int.scaled_value(7.0), 7.0);

    let no_tag_type = mapping(json!({
        "mods": [{"name": "Damage", "mod_type": "INC", "value": null, "flags": 0,
                  "keyword_flags": 0, "tags": [{"stat": "Int"}]}],
        "groups": [], "div": null, "mult": null, "value": null, "base": null, "skill_flag": null
    }));
    assert!(no_tag_type.is_err());
    Ok(())
}

#[test]
fn skill_type_tags_need_a_skill_type() -> TestResult {
    let load = |fields: &Value| {
        let mut tag = fields.clone();
        tag["type"] = json!("SkillType");
        mapping(json!({
            "mods": [{"name": "Damage", "mod_type": "INC", "value": null, "flags": 0,
                      "keyword_flags": 0, "tags": [tag]}],
            "groups": [], "div": null, "mult": null, "value": null, "base": null,
            "skill_flag": null
        }))
    };
    load(&json!({"skillType": "Spell"}))?;
    load(&json!({"skillTypeList": ["Spell", "RangedAttack"], "neg": true}))?;
    for malformed in [
        json!({"neg": true}),
        json!({"skillType": ""}),
        json!({"skillType": 2}),
        json!({"skillTypeList": []}),
        json!({"skillTypeList": ["Spell", null]}),
    ] {
        let message = load(&malformed).err().map_or_default(|e| e.to_string());
        let expected = format!("a SkillType tag has no valid skill type: {malformed}");
        assert!(message.contains(&expected), "{malformed}: {message}");
    }
    Ok(())
}

#[test]
fn skill_stat_groups_and_scalars() -> TestResult {
    let grouped = mapping(json!({
        "mods": [{"name": "Condition:AncestrallyBoosted", "mod_type": "FLAG", "value": true,
                  "flags": 0, "keyword_flags": 0, "tags": []}],
        "groups": [{"mods": [{"name": "FistOfWarCooldown", "mod_type": "BASE", "value": null,
                              "flags": 0, "keyword_flags": 0, "tags": []}],
                    "div": 1000, "mult": null, "value": null, "base": null}],
        "div": null, "mult": null, "value": null, "base": null, "skill_flag": null
    }))?;
    assert_eq!(grouped.mods.len(), 1);
    assert_eq!(grouped.groups[0].mods.len(), 1);
    assert_eq!(grouped.groups[0].scaled_value(2000.0), 2.0);

    let arrow = mapping(json!({
        "mods": [], "groups": [], "div": null, "mult": -1, "value": null, "base": 2,
        "skill_flag": "arrow"
    }))?;
    assert_eq!(arrow.skill_flag.as_deref(), Some("arrow"));
    // stat * mult / div + base
    assert_eq!(arrow.scaled_value(5.0), -3.0);
    Ok(())
}

#[test]
fn registers_high_precision_mods_in_store_state() -> TestResult {
    let mods: Vec<HighPrecisionMod> = serde_json::from_value(json!([
        {"name": "CritChance", "mod_type": "BASE", "precision": 2},
        {"name": "LifeRegen", "mod_type": "BASE", "precision": 1}
    ]))?;
    let mut state = StoreState::default();
    register_high_precision_mods(&mods, &mut state);
    let places = |name: &str| {
        state
            .high_precision
            .get(name)
            .and_then(|m| m.get(&ModType::Base))
    };
    assert_eq!(places("CritChance"), Some(&2));
    assert_eq!(places("LifeRegen"), Some(&1));
    assert_eq!(places("Other"), None);
    Ok(())
}

/// The client `base_number_of_weapon_sets` gives the weapon sets; `AdditionalWeaponSet` adds one,
/// and an active third set shows all.
#[test]
fn weapon_sets_follow_the_client_base_sets() -> Result<(), Box<dyn std::error::Error>> {
    let mut character = pob_fixtures::poe2_constants()?.character;
    let counts = |character: &pob_data_gen::constants::Poe2CharacterConstants| {
        [(false, false), (false, true), (true, false)]
            .map(|(third, additional)| character.weapon_set_count(third, additional))
    };
    assert_eq!(counts(&character), [2, 3, 3]);
    character.base_number_of_weapon_sets = 1;
    assert_eq!(counts(&character), [1, 2, 3]);
    character.base_number_of_weapon_sets = 3;
    assert_eq!(counts(&character), [3, 3, 3]);
    Ok(())
}
