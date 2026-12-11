//! Integration tests for the `base_mods` of skills (`PoE 1`) and stat sets (`PoE 2`).

use pob_data_gen::game_data::{GameDataBundle, SkillDef};
use serde_json::Value;

const NO_BASE_MODS: &str = r#"{
  "game": "poe1", "upstream_commit": "abc123", "bases": [], "gems": [],
  "skills": [{
    "quality_stats": [], "alt_quality_stats": [],
    "id": "Plain", "name": "Plain", "is_support": false, "levels": [], "skill_types": [],
    "require_skill_types": [], "exclude_skill_types": [], "add_skill_types": [],
    "damage_effectiveness": null, "cast_time": null, "incremental_effectiveness": null,
    "base_effectiveness": null,
    "stat_sets": [{"base_flags": [], "stat_map": {}, "label": null, "base_effectiveness": null, "incremental_effectiveness": null,
                   "stat_keys": [], "constant_stats": [], "levels": []}]
  }]
}"#;

/// A skill with one mod of each kind, and a stat set that has a flag.
const WITH_BASE_MODS: &str = r#"{
  "game": "poe2", "upstream_commit": "def456", "bases": [], "gems": [],
  "skills": [{
    "quality_stats": [], "alt_quality_stats": [],
    "id": "BloodRage", "name": "Blood Rage", "is_support": false, "levels": [],
    "skill_types": [], "require_skill_types": [], "exclude_skill_types": [],
    "add_skill_types": [], "damage_effectiveness": null, "cast_time": null,
    "incremental_effectiveness": null, "base_effectiveness": null,
    "base_mods": [
      {"name": "SkillData", "mod_type": "LIST", "value": {"key": "thisIsNotABuff", "value": true},
       "flags": 0, "keyword_flags": 0, "tags": []},
      {"name": "Speed", "mod_type": "INC", "value": 20, "flags": 0, "keyword_flags": 0,
       "tags": [{"type": "GlobalEffect", "effectType": "Aura"}]}
    ],
    "stat_sets": [{
      "base_flags": [], "stat_map": {},
      "label": null, "base_effectiveness": null, "incremental_effectiveness": null,
      "stat_keys": [], "constant_stats": [], "levels": [],
      "base_mods": [
        {"name": "auraCannotAffectSelf", "mod_type": "FLAG", "value": true, "flags": 0,
         "keyword_flags": 0, "tags": []},
        {"name": "Life", "mod_type": "BASE", "value": -5, "flags": 0, "keyword_flags": 0,
         "tags": [{"type": "Condition", "var": "Effective"}]},
        {"name": "Damage", "mod_type": "MORE", "value": 10, "flags": 0, "keyword_flags": 0,
         "tags": []}
      ]
    }]
  }]
}"#;

fn only_skill(json: &str) -> Option<SkillDef> {
    let tables = serde_json::from_str(json).ok()?;
    let data = pob_fixtures::complete_game_data(tables);
    let bundle = serde_json::from_value::<GameDataBundle>(data).ok()?;
    bundle.skills.into_iter().next()
}

#[test]
fn bundle_without_base_mods_loads_with_empty_lists() {
    let skill = only_skill(NO_BASE_MODS);
    assert!(skill.is_some());
    let Some(skill) = skill else {
        return;
    };
    assert_eq!(
        skill.base_mods,
        [] as [pob_data_gen::constants::StatModTemplate; 0]
    );
    assert!(skill.stat_sets.iter().all(|set| set.base_mods.is_empty()));
}

#[test]
fn loads_base_mods_of_skill_and_stat_set() {
    let skill = only_skill(WITH_BASE_MODS);
    assert!(skill.is_some());
    let Some(skill) = skill else {
        return;
    };
    let kinds: Vec<_> = skill
        .base_mods
        .iter()
        .map(|m| m.mod_type.as_str())
        .collect();
    assert_eq!(kinds, ["LIST", "INC"]);
    assert_eq!(skill.base_mods[0].name, "SkillData");
    assert_eq!(skill.base_mods[0].value["key"], "thisIsNotABuff");
    assert_eq!(skill.base_mods[1].tags[0].tag_type, "GlobalEffect");

    let set_mods = &skill.stat_sets[0].base_mods;
    let kinds: Vec<_> = set_mods.iter().map(|m| m.mod_type.as_str()).collect();
    assert_eq!(kinds, ["FLAG", "BASE", "MORE"]);
    assert_eq!(set_mods[0].name, "auraCannotAffectSelf");
    assert_eq!(set_mods[0].value, Value::Bool(true));
    assert_eq!(set_mods[1].tags[0].fields["var"], "Effective");
}

#[test]
fn empty_base_mods_are_not_serialized() {
    let skill = only_skill(NO_BASE_MODS);
    assert!(skill.is_some());
    let Some(skill) = skill else {
        return;
    };
    let json = serde_json::to_value(&skill).unwrap_or(Value::Null);
    assert!(json.get("base_mods").is_none());
    assert!(json["stat_sets"][0].get("base_mods").is_none());

    let skill = only_skill(WITH_BASE_MODS);
    let json = serde_json::to_value(&skill).unwrap_or(Value::Null);
    assert_eq!(json["base_mods"].as_array().map(Vec::len), Some(2));
    assert_eq!(
        json["stat_sets"][0]["base_mods"].as_array().map(Vec::len),
        Some(3)
    );
}

#[test]
fn plus_version_of_loads_and_is_optional() {
    let plain = only_skill(NO_BASE_MODS);
    assert_eq!(
        plain.as_ref().map(|s| s.plus_version_of.clone()),
        Some(None)
    );
    let json = NO_BASE_MODS.replace(
        r#""id": "Plain","#,
        r#""id": "Plain", "plus_version_of": "SupportBase","#,
    );
    let skill = only_skill(&json);
    assert_eq!(
        skill.as_ref().and_then(|s| s.plus_version_of.as_deref()),
        Some("SupportBase")
    );
    let out = serde_json::to_value(&skill).unwrap_or(Value::Null);
    assert_eq!(out["plus_version_of"], "SupportBase");
    let out = serde_json::to_value(&plain).unwrap_or(Value::Null);
    assert!(out.get("plus_version_of").is_none());
}
