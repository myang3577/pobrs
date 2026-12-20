//! Unit tests for the strict loaders of the hand-written `data-src` minion and boss skill files.

use std::path::{Path, PathBuf};

use pob_core::Game;
use serde_json::{Value, json};

use super::super::source::{
    MinionFileKind, MinionSourceFile, load_minion_sources, load_poe1_boss_skills_source,
    load_poe2_boss_skills, parse_bytes, parse_minion_file, parse_poe1_boss_skills,
    parse_poe2_boss_skills,
};

const MINIONS: &str = "data-src/poe1/minions/minions.json";
const BOSSES: &str = "data-src/poe1/boss_skills.json";

/// Asserts that `result` fails with a message that contains every part of `parts`.
fn assert_fails<T>(result: Result<T, String>, parts: &[&str]) -> Result<(), String> {
    let Err(err) = result else {
        return Err(format!("expected an error with {parts:?}"));
    };
    for part in parts {
        if !err.contains(part) {
            return Err(format!("error '{err}' does not contain '{part}'"));
        }
    }
    Ok(())
}

fn minions(kind: MinionFileKind, value: Value) -> Result<MinionSourceFile, String> {
    parse_minion_file(Path::new(MINIONS), value, kind)
}

fn spectre_entry(fields: &Value) -> Value {
    let mut entry = json!({ "variety_id": "Metadata/Monsters/Zombie" });
    if let (Some(entry), Some(fields)) = (entry.as_object_mut(), fields.as_object()) {
        entry.extend(fields.clone());
    }
    entry
}

fn boss_file(skill_fields: &Value) -> Value {
    let mut skill = json!({ "name": "Boss Slam", "granted_id": "BossSlam" });
    if let (Some(skill), Some(fields)) = (skill.as_object_mut(), skill_fields.as_object()) {
        skill.extend(fields.clone());
    }
    json!({ "bosses": [{
        "name": "Boss",
        "monster_id": "Metadata/Monsters/Boss",
        "earlier_uber": false,
        "map_boss": true,
        "skills": [skill],
    }]})
}

fn poe2_skill(version_fields: &Value) -> Value {
    let mut version = json!({
        "damage_type": "Spell",
        "speed": 1000,
        "damage": { "Fire": { "lowest": 1.0, "per_roll_percent": 0.01 } },
        "penetration": { "FirePen": 8 },
        "enemy_mods": [],
    });
    if let (Some(version), Some(fields)) = (version.as_object_mut(), version_fields.as_object()) {
        version.extend(fields.clone());
    }
    json!({ "Fireball": { "pinnacle_is_uber": false, "base": version, "uber": version } })
}

#[test]
fn the_committed_data_src_files_pass_the_strict_loaders() -> Result<(), String> {
    let data_src = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../data-src");
    for game in [Game::Poe1, Game::Poe2] {
        let sources = load_minion_sources(&data_src, game)?;
        assert!(!sources.minions.entries.is_empty());
        assert!(!sources.spectres.entries.is_empty());
    }
    let poe1 = load_poe1_boss_skills_source(&data_src)?;
    assert!(poe1.bosses.iter().all(|boss| !boss.name.is_empty()));
    assert!(!load_poe2_boss_skills(&data_src)?.is_empty());
    Ok(())
}

#[test]
fn a_duplicate_json_key_fails_with_its_path() -> Result<(), String> {
    let bytes = br#"{ "entries": [{ "variety_id": "A", "hostile": true, "hostile": false }] }"#;
    assert_fails(
        parse_bytes(Path::new(MINIONS), bytes),
        &[MINIONS, "duplicate key `entries[0].hostile`"],
    )
}

#[test]
fn an_unknown_minion_field_fails_with_the_file_and_entry() -> Result<(), String> {
    let file = json!({ "entries": [spectre_entry(&json!({ "recommended_specter": true }))] });
    assert_fails(
        minions(MinionFileKind::Spectres, file),
        &[
            MINIONS,
            "entries[0] 'Metadata/Monsters/Zombie'",
            "unknown field `recommended_specter`",
        ],
    )?;
    let custom = json!({ "entries": [], "custom": { "Relic": { "name": "Relic", "lifee": 1 } } });
    assert_fails(
        minions(MinionFileKind::Minions, custom),
        &["custom 'Relic'", "unknown field `lifee`"],
    )?;
    let top = json!({ "entries": [], "extra": [] });
    assert_fails(
        minions(MinionFileKind::Minions, top),
        &["top level", "unknown field `extra`"],
    )
}

#[test]
fn an_unknown_modifier_field_fails() -> Result<(), String> {
    let modifier = json!({
        "name": "Damage", "mod_type": "INC", "value": 10, "flags": 0, "keyword_flags": 0,
        "tags": [], "keyword": 1,
    });
    let file = json!({ "entries": [spectre_entry(&json!({ "extra_mods": [modifier] }))] });
    assert_fails(
        minions(MinionFileKind::Spectres, file),
        &["entries[0]", "unknown field `keyword`"],
    )
}

#[test]
fn a_duplicate_minion_id_fails() -> Result<(), String> {
    let entry = spectre_entry(&json!({}));
    let file = json!({ "entries": [entry, entry] });
    assert_fails(
        minions(MinionFileKind::Spectres, file),
        &[
            MINIONS,
            "entries[1]",
            "duplicate id 'Metadata/Monsters/Zombie'",
        ],
    )?;
    let file = json!({
        "entries": [{ "id": "Relic", "variety_id": "Metadata/Monsters/Relic" }],
        "custom": { "Relic": { "name": "Relic", "life": 1, "fire_resist": 0, "cold_resist": 0,
            "lightning_resist": 0, "chaos_resist": 0, "damage": 1, "damage_spread": 0,
            "attack_time": 1, "base_damage_ignores_attack_speed": false, "hostile": false,
            "monster_tags": [], "skill_list": [] } },
    });
    assert_fails(
        minions(MinionFileKind::Minions, file),
        &["entries[0]", "duplicate id 'Relic'"],
    )
}

#[test]
fn malformed_minion_values_fail() -> Result<(), String> {
    let cases = [
        (
            MinionFileKind::Spectres,
            json!({ "variety_id": " " }),
            "`variety_id` is empty",
        ),
        (
            MinionFileKind::Spectres,
            json!({ "extra_skills": ["Slam", "Slam"] }),
            "`extra_skills` lists 'Slam' twice",
        ),
        (
            MinionFileKind::Spectres,
            json!({ "limit": "ActiveZombieLimit" }),
            "`limit` is not allowed",
        ),
        (
            MinionFileKind::Minions,
            json!({ "recommended_spectre": true }),
            "apply only to spectres.json",
        ),
        (
            MinionFileKind::Spectres,
            json!({ "hostile": "yes" }),
            "invalid type",
        ),
    ];
    for (kind, fields, message) in cases {
        let file = json!({ "entries": [spectre_entry(&fields)] });
        assert_fails(minions(kind, file), &[MINIONS, "entries[0]", message])?;
    }
    Ok(())
}

#[test]
fn an_unknown_boss_field_fails_with_the_file_and_entry() -> Result<(), String> {
    let path = Path::new(BOSSES);
    assert_fails(
        parse_poe1_boss_skills(path, boss_file(&json!({ "skill_uber_index": 2 }))),
        &[
            BOSSES,
            "bosses[0] 'Boss'",
            "unknown field `skill_uber_index`",
        ],
    )?;
    let old_method = json!({ "damage": { "Physical": { "base": 10, "range": 0 } } });
    assert_fails(
        parse_poe1_boss_skills(path, boss_file(&json!({ "old_method": old_method }))),
        &["bosses[0] 'Boss'", "unknown field `range`"],
    )
}

#[test]
fn malformed_boss_skill_values_fail() -> Result<(), String> {
    let damage = |kind: &str, base: f64, range: f64| json!({ "old_method": { "damage": { kind: { "base": base, "range_percent": range } } } });
    let cases = [
        (damage("Phys", 10.0, 0.0), "unknown damage type 'Phys'"),
        (damage("Physical", 0.0, 0.0), "`base` is 0"),
        (
            damage("Physical", 10.0, 100.0),
            "`range_percent` of Physical is 100",
        ),
        (
            json!({ "old_method": { "damage": {} } }),
            "`old_method.damage` is empty",
        ),
        (json!({ "skill_index": 0 }), "are 1-based"),
        (json!({ "speed_mult": 0 }), "must be greater than 0"),
        (
            json!({ "extra_damage_mult": -1 }),
            "`extra_damage_mult` is -1",
        ),
        (json!({ "granted_id": "" }), "`granted_id` is empty"),
    ];
    for (fields, message) in cases {
        assert_fails(
            parse_poe1_boss_skills(Path::new(BOSSES), boss_file(&fields)),
            &[BOSSES, "bosses[0] 'Boss'", "skill 'Boss Slam'", message],
        )?;
    }
    Ok(())
}

#[test]
fn duplicate_bosses_and_boss_skills_fail() -> Result<(), String> {
    let mut file = boss_file(&json!({}));
    let boss = file["bosses"][0].clone();
    if let Some(bosses) = file["bosses"].as_array_mut() {
        let mut other = boss.clone();
        other["name"] = json!("Other");
        other["monster_id"] = json!("Metadata/Monsters/Other");
        bosses.push(other);
    }
    assert_fails(
        parse_poe1_boss_skills(Path::new(BOSSES), file.clone()),
        &[
            BOSSES,
            "boss 'Other' skill 'Boss Slam'",
            "duplicate id 'Boss Slam'",
        ],
    )?;
    file["bosses"][1] = boss;
    assert_fails(
        parse_poe1_boss_skills(Path::new(BOSSES), file),
        &["boss 'Boss'", "duplicate id 'Boss'"],
    )
}

#[test]
fn malformed_poe2_boss_skills_fail() -> Result<(), String> {
    const FILE: &str = "data-src/poe2/boss_skills.json";
    let path = Path::new(FILE);
    parse_poe2_boss_skills(path, poe2_skill(&json!({})))?;
    let cases = [
        (json!({ "use_time": 1 }), "unknown field `use_time`"),
        (
            json!({ "damage": { "Fyre": { "lowest": 1.0, "per_roll_percent": 0.0 } } }),
            "unknown key 'Fyre' in `damage`",
        ),
        (
            json!({ "penetration": { "FirePenetration": 8 } }),
            "unknown key 'FirePenetration'",
        ),
        (
            json!({ "damage_type": "Magic" }),
            "unknown `damage_type` 'Magic'",
        ),
        (json!({ "damage": {} }), "`damage` is empty"),
        (json!({ "speed": 0 }), "`speed` is 0"),
    ];
    for (fields, message) in cases {
        assert_fails(
            parse_poe2_boss_skills(path, poe2_skill(&fields)),
            &[FILE, "skill 'Fireball'", message],
        )?;
    }
    Ok(())
}
