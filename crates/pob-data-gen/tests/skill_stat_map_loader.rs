//! Integration tests for the per-skill `stat_map` and `quality_stats` of the game data bundle.

use pob_data_gen::game_data::GameDataBundle;

/// `PoE` 1 style skill: quality stats and a local stat map on its only stat set. The level row has
/// one value per stat key, as the exporter pads rows the way upstream does.
const SKILLS: &str = r#"{
  "game": "poe1", "upstream_commit": "abc123", "bases": [], "gems": [],
  "skills": [
    {"id": "Determination", "name": "Determination", "is_support": false, "levels": [],
     "skill_types": ["Aura"], "exclude_skill_types": [], "add_skill_types": [],
     "require_skill_types": [], "cast_time": null, "damage_effectiveness": null,
     "base_effectiveness": null, "incremental_effectiveness": null,
     "quality_stats": [
       {"stat": "base_skill_area_of_effect_+%", "per_quality": 2.5, "stat_set_indexes": []},
       {"stat": "active_skill_base_radius_+", "per_quality": 0.2, "stat_set_indexes": [0, 1]}
     ],
     "alt_quality_stats": [
       {"stat": "skill_detonation_time_+%", "per_quality": -2, "stat_set_indexes": []}
     ],
     "stat_sets": [{
       "label": null, "base_effectiveness": null, "incremental_effectiveness": null,
       "stat_keys": ["armour_stat", "flag_stat"], "constant_stats": [],
       "levels": [{"level": 1, "actor_level": null, "base_multiplier": 1.5,
                   "values": [40, 1]},
                  {"level": 2, "actor_level": null, "values": [41, 1]}],
       "stat_map": {
         "armour_stat": {
           "mods": [{"name": "Armour", "mod_type": "MORE", "value": null, "flags": 0,
                     "keyword_flags": 0,
                     "tags": [{"type": "GlobalEffect", "effectType": "Aura"}]}],
           "groups": [], "div": 4.0, "mult": 3.0, "value": null, "base": 1.0, "skill_flag": null
         },
         "flag_stat": {
           "mods": [], "groups": [], "div": null, "mult": null, "value": null, "base": null,
           "skill_flag": "hit"
         }
       }
     }]},
    {"id": "Plain", "name": "Plain", "is_support": true, "levels": [], "skill_types": [],
     "require_skill_types": [], "exclude_skill_types": [], "add_skill_types": [],
     "damage_effectiveness": null, "cast_time": null, "incremental_effectiveness": null,
     "base_effectiveness": null,
     "stat_sets": [{"label": "Only set", "base_effectiveness": 1.0,
                    "incremental_effectiveness": 0.5, "stat_keys": [],
                    "constant_stats": [], "levels": []}]}
  ]
}
"#;

fn load(json: &str) -> Result<GameDataBundle, String> {
    serde_json::from_str::<GameDataBundle>(json).map_err(|err| format!("bad bundle: {err}"))
}

#[test]
fn loads_quality_stats() {
    let data = load(SKILLS);
    assert!(data.is_ok(), "{data:?}");
    let Ok(data) = data else {
        return;
    };
    let Some(skill) = data.skills.iter().find(|s| s.id == "Determination") else {
        return;
    };
    assert_eq!(skill.quality_stats.len(), 2);
    assert_eq!(skill.quality_stats[0].stat, "base_skill_area_of_effect_+%");
    assert!((skill.quality_stats[0].per_quality - 2.5).abs() < f64::EPSILON);
    assert_eq!(skill.quality_stats[0].stat_set_indexes, [] as [u32; 0]);
    assert_eq!(skill.quality_stats[1].stat_set_indexes, vec![0, 1]);
}

#[test]
fn loads_stat_level_base_multiplier_and_defaults_it_to_none() -> Result<(), String> {
    let data = load(SKILLS)?;
    let skill = data
        .skills
        .iter()
        .find(|s| s.id == "Determination")
        .ok_or("missing skill")?;
    let levels = &skill.stat_sets[0].levels;
    assert_eq!(levels[0].base_multiplier, Some(1.5));
    assert_eq!(levels[1].base_multiplier, None);
    Ok(())
}

#[test]
fn loads_alt_quality_stats_and_defaults_them_to_empty() {
    let Ok(data) = load(SKILLS) else {
        return;
    };
    let alt = data.skills.iter().find(|s| s.id == "Determination");
    assert_eq!(
        alt.map(|s| s.alt_quality_stats.len()),
        Some(1),
        "alt quality stats of the skill"
    );
    assert_eq!(
        alt.map(|s| s.alt_quality_stats[0].stat.as_str()),
        Some("skill_detonation_time_+%")
    );
    let plain = data.skills.iter().find(|s| s.id == "Plain");
    assert_eq!(plain.map(|s| s.alt_quality_stats.len()), Some(0));
}

#[test]
fn loads_skill_local_stat_map_with_shared_mapping_schema() {
    let Ok(data) = load(SKILLS) else {
        return;
    };
    let Some(skill) = data.skills.iter().find(|s| s.id == "Determination") else {
        return;
    };
    let map = &skill.stat_sets[0].stat_map;
    assert_eq!(map.len(), 2);
    let Some(armour) = map.get("armour_stat") else {
        return;
    };
    assert_eq!(armour.mods.len(), 1);
    assert_eq!(armour.mods[0].name, "Armour");
    assert_eq!(armour.mods[0].mod_type, "MORE");
    assert_eq!(armour.mods[0].tags[0].tag_type, "GlobalEffect");
    // 40 * 3 / 4 + 1
    assert!((armour.scaled_value(40.0) - 31.0).abs() < 1e-9);
    let flag = map.get("flag_stat").map(|m| m.skill_flag.as_deref());
    assert_eq!(flag, Some(Some("hit")));
}

#[test]
fn skills_without_new_fields_load_with_empty_defaults() {
    let Ok(data) = load(SKILLS) else {
        return;
    };
    let Some(plain) = data.skills.iter().find(|s| s.id == "Plain") else {
        return;
    };
    assert_eq!(
        plain.quality_stats,
        [] as [pob_data_gen::game_data::QualityStatDef; 0]
    );
    assert!(plain.stat_sets.iter().all(|set| set.stat_map.is_empty()));

    let legacy = SKILLS
        .replace(r#""quality_stats": ["#, r#""unused_quality_stats": ["#)
        .replace(r#""stat_map": {"#, r#""unused_stat_map": {"#);
    let Ok(legacy) = load(&legacy) else {
        return;
    };
    let Some(skill) = legacy.skills.iter().find(|s| s.id == "Determination") else {
        return;
    };
    assert_eq!(
        skill.quality_stats,
        [] as [pob_data_gen::game_data::QualityStatDef; 0]
    );
    assert!(skill.stat_sets[0].stat_map.is_empty());
}

#[test]
fn rejects_malformed_stat_map_entry() {
    let broken = SKILLS.replace(r#""groups": [], "div": 4.0"#, r#""div": 4.0"#);
    let err = load(&broken).err().unwrap_or_default();
    assert!(err.contains("groups"), "{err}");
}

#[test]
fn rejects_quality_stat_without_value() {
    let broken = SKILLS.replace(r#""per_quality": 2.5, "#, "");
    let err = load(&broken).err().unwrap_or_default();
    assert!(err.contains("per_quality"), "{err}");
}
