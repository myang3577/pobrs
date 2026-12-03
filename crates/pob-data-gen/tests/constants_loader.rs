//! Integration tests for the game constants bundle loader and lookup helpers.

use std::fs;
use std::path::PathBuf;

use pob_core::Game;
use pob_core::mod_db::{ModType, StoreState};
use pob_data_gen::constants::{GameConstantsBundle, HighPrecisionModEntry};
use serde_json::json;

const FIXTURE: &str = r#"{
  "game": "poe1",
  "upstream_commit": "abc123",
  "character_constants": {"base_maximum_all_resistances_%": 75, "max_power_charges": 3},
  "game_constants": {"EnergyShieldRatioOfLife": 40},
  "monster_constants": {"base_maximum_mana": 200},
  "misc_constants": {"ResistFloor": -200, "MaxEnemyLevel": 85, "ServerTickRate": 30.303030303030305},
  "high_precision_mods": [
    {"name": "CritChance", "mod_type": "BASE", "precision": 2},
    {"name": "LifeRegen", "mod_type": "BASE", "precision": 1}
  ],
  "monster_tables": {
    "monsterLifeTable": [22, 26, 31],
    "monsterDamageTable": [4.9899997711182, 5.5599999427795]
  },
  "skill_stat_map": {
    "base_skill_effect_duration": {
      "mods": [{"name": "SkillData", "mod_type": "LIST", "value": {"key": "duration"},
                "flags": 0, "keyword_flags": 0, "tags": []}],
      "groups": [], "div": 1000, "mult": null, "value": null, "base": null, "skill_flag": null
    },
    "spell_damage_+%_per_10_int": {
      "mods": [{"name": "Damage", "mod_type": "INC", "value": null, "flags": 2,
                "keyword_flags": 131072,
                "tags": [{"type": "PerStat", "stat": "Int", "div": 10}]}],
      "groups": [], "div": null, "mult": null, "value": null, "base": null, "skill_flag": null
    },
    "ancestral_slam_interval_duration": {
      "mods": [{"name": "Condition:AncestrallyBoosted", "mod_type": "FLAG", "value": true,
                "flags": 0, "keyword_flags": 0, "tags": []}],
      "groups": [{"mods": [{"name": "FistOfWarCooldown", "mod_type": "BASE", "value": null,
                            "flags": 0, "keyword_flags": 0, "tags": []}],
                  "div": 1000, "mult": null, "value": null, "base": null}],
      "div": null, "mult": null, "value": null, "base": null, "skill_flag": null
    },
    "arrow_skill": {
      "mods": [], "groups": [], "div": null, "mult": -1, "value": null, "base": 2,
      "skill_flag": "arrow"
    }
  }
}"#;

fn load(json: &str) -> Result<GameConstantsBundle, String> {
    serde_json::from_str(json).map_err(|err| err.to_string())
}

fn fixture() -> Option<GameConstantsBundle> {
    load(FIXTURE).ok()
}

#[test]
fn fixture_loads() {
    assert_eq!(load(FIXTURE).err(), None);
}

#[test]
fn loads_fixture_and_looks_up_character_constants() {
    let Some(data) = fixture() else {
        return;
    };
    assert_eq!(data.game, Game::Poe1);
    assert_eq!(data.upstream_commit, "abc123");
    assert_eq!(data.character_const("max_power_charges"), Some(3.0));
    assert_eq!(
        data.character_const("base_maximum_all_resistances_%"),
        Some(75.0)
    );
    assert_eq!(data.character_const("missing"), None);
    assert_eq!(
        data.game_constants.get("EnergyShieldRatioOfLife"),
        Some(&40.0)
    );
    assert_eq!(
        data.monster_constants.get("base_maximum_mana"),
        Some(&200.0)
    );
}

#[test]
fn monster_stat_lookup_clamps_levels() {
    let Some(data) = fixture() else {
        return;
    };
    assert_eq!(
        data.monster_stat_at_level("monsterLifeTable", 1),
        Some(22.0)
    );
    assert_eq!(
        data.monster_stat_at_level("monsterLifeTable", 3),
        Some(31.0)
    );
    // Level 0 clamps up to level 1. Levels past the end clamp to the last entry.
    assert_eq!(
        data.monster_stat_at_level("monsterLifeTable", 0),
        Some(22.0)
    );
    assert_eq!(
        data.monster_stat_at_level("monsterLifeTable", 100),
        Some(31.0)
    );
    assert_eq!(
        data.monster_stat_at_level("monsterLifeTable", u32::MAX),
        Some(31.0)
    );
    assert_eq!(
        data.monster_stat_at_level("monsterDamageTable", 2),
        Some(5.559_999_942_779_5)
    );
    assert_eq!(data.monster_stat_at_level("missingTable", 1), None);
}

#[test]
fn skill_stat_lookup_returns_mod_templates() {
    let Some(data) = fixture() else {
        return;
    };
    assert!(data.skill_stat("missing").is_none());

    let duration = data.skill_stat("base_skill_effect_duration");
    assert_eq!(duration.map(|s| s.div), Some(Some(1000.0)));
    assert_eq!(duration.map(|s| s.scaled_value(5000.0)), Some(5.0));
    let template = duration.and_then(|s| s.mods.first());
    assert_eq!(template.map(|m| m.name.as_str()), Some("SkillData"));
    assert_eq!(
        template.map(|m| m.value.clone()),
        Some(json!({"key": "duration"}))
    );

    let per_int = data.skill_stat("spell_damage_+%_per_10_int");
    let template = per_int.and_then(|s| s.mods.first());
    assert_eq!(template.map(|m| m.mod_type.as_str()), Some("INC"));
    assert_eq!(
        template.map(|m| (m.flags, m.keyword_flags)),
        Some((2, 131_072))
    );
    let tag = template.and_then(|m| m.tags.first());
    assert_eq!(tag.map(|t| t.tag_type.as_str()), Some("PerStat"));
    assert_eq!(tag.and_then(|t| t.fields.get("stat")), Some(&json!("Int")));
    assert_eq!(tag.and_then(|t| t.fields.get("div")), Some(&json!(10)));
    assert_eq!(per_int.map(|s| s.scaled_value(7.0)), Some(7.0));
}

#[test]
fn skill_stat_groups_and_scalars() {
    let Some(data) = fixture() else {
        return;
    };
    let grouped = data.skill_stat("ancestral_slam_interval_duration");
    assert_eq!(grouped.map(|s| s.mods.len()), Some(1));
    let group = grouped.and_then(|s| s.groups.first());
    assert_eq!(group.map(|g| g.mods.len()), Some(1));
    assert_eq!(group.map(|g| g.scaled_value(2000.0)), Some(2.0));

    let arrow = data.skill_stat("arrow_skill");
    assert_eq!(arrow.and_then(|s| s.skill_flag.as_deref()), Some("arrow"));
    // stat * mult / div + base
    assert_eq!(arrow.map(|s| s.scaled_value(5.0)), Some(-3.0));
}

#[test]
fn rejects_malformed_fields() {
    assert!(load("{").is_err());
    let missing = FIXTURE.replace("\"upstream_commit\": \"abc123\",", "");
    assert!(
        load(&missing)
            .err()
            .is_some_and(|e| e.contains("upstream_commit"))
    );
    let bad_game = FIXTURE.replace("\"poe1\"", "\"poe9\"");
    assert!(load(&bad_game).is_err());
    let bad_tag = FIXTURE.replace("\"type\": \"PerStat\", ", "");
    assert!(load(&bad_tag).is_err());
}

#[test]
fn from_path_reports_read_parse_and_validation_errors() {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR"));
    let good = dir.join("constants-loader-good.json");
    assert!(fs::write(&good, FIXTURE).is_ok());
    assert!(GameConstantsBundle::from_path(&good).is_ok());

    let bad = dir.join("constants-loader-bad.json");
    assert!(fs::write(&bad, "{").is_ok());
    assert!(GameConstantsBundle::from_path(&bad).is_err());
    assert!(GameConstantsBundle::from_path(&dir.join("missing.json")).is_err());

    let empty = dir.join("constants-loader-empty-table.json");
    let empty_json = FIXTURE.replace("[22, 26, 31]", "[]");
    assert!(fs::write(&empty, empty_json).is_ok());
    let err = GameConstantsBundle::from_path(&empty)
        .err()
        .unwrap_or_default();
    assert!(err.contains("monsterLifeTable is empty"));
}

#[test]
fn misc_constants_lookup() {
    let Some(data) = fixture() else {
        return;
    };
    assert_eq!(data.misc_const("ResistFloor"), Some(-200.0));
    assert_eq!(data.misc_const("MaxEnemyLevel"), Some(85.0));
    assert_eq!(data.misc_const("Missing"), None);
}

#[test]
fn old_bundles_without_misc_fields_still_load() {
    let old = r#"{"game": "poe2", "upstream_commit": "x", "character_constants": {},
        "game_constants": {}, "monster_constants": {}, "monster_tables": {},
        "skill_stat_map": {}}"#;
    let data = load(old).ok();
    assert_eq!(data.as_ref().map(|d| d.misc_constants.len()), Some(0));
    assert_eq!(data.map(|d| d.high_precision_mods.len()), Some(0));
}

#[test]
fn registers_high_precision_mods_in_store_state() {
    let Some(data) = fixture() else {
        return;
    };
    let mut state = StoreState::default();
    assert_eq!(data.register_high_precision_mods(&mut state), Ok(()));
    let places = |name: &str| {
        state
            .high_precision
            .get(name)
            .and_then(|m| m.get(&ModType::Base))
    };
    assert_eq!(places("CritChance"), Some(&2));
    assert_eq!(places("LifeRegen"), Some(&1));
    assert_eq!(places("Other"), None);
}

#[test]
fn rejects_unknown_high_precision_mod_type() {
    let Some(mut data) = fixture() else {
        return;
    };
    data.high_precision_mods.push(HighPrecisionModEntry {
        name: "Odd".to_owned(),
        mod_type: "WEIRD".to_owned(),
        precision: 1,
    });
    let mut state = StoreState::default();
    let result = data.register_high_precision_mods(&mut state);
    assert_eq!(result, Err("unknown mod type WEIRD on Odd".to_owned()));
}
