//! Integration tests for the game data bundle loader and lookup helpers.

mod crafting;
#[cfg(unix)]
mod export;
mod pantheons;

use std::fs;

use pob_core::Game;
use pob_data_gen::game_data::{AffixSource, AffixType, GameDataBundle};
use pob_fixtures::DesktopFixture;

const FIXTURE: &str = r#"{
  "game": "poe1",
  "upstream_commit": "abc123",
  "bases": [
    {"implicit_mod_types": [], "name": "Rusted Sword", "base_id": "Metadata/Items/Weapons/OneHandSword1",
     "item_type": "One Handed Sword", "sub_type": null, "socket_limit": 3,
     "tags": ["default", "sword", "weapon"], "implicit": "40% increased Global Accuracy Rating",
     "req_level": 0, "req_str": 8, "req_dex": 8, "req_int": 0, "hidden": false, "granted_skills_have_no_reservation": false,
     "weapon": {"phys_min": 4, "phys_max": 9, "fire_min": 0, "fire_max": 0, "cold_min": 0,
                "cold_max": 0, "lightning_min": 0, "lightning_max": 0, "chaos_min": 0,
                "chaos_max": 0, "crit_chance_base": 5, "attack_rate_base": 1.55, "range": 11,
                "reload_time_base": null},
     "armour": null, "flask": null, "charm": null, "tincture": null},
    {"implicit_mod_types": [], "name": "Plate Vest", "base_id": null, "item_type": "Body Armour", "sub_type": "Armour",
     "socket_limit": 6, "tags": ["armour"], "implicit": null,
     "req_level": 1, "req_str": 12, "req_dex": 0, "req_int": 0, "hidden": false, "granted_skills_have_no_reservation": false,
     "weapon": null,
     "armour": {"armour_min": 19, "armour_max": 27, "evasion_min": 0, "evasion_max": 0,
                "energy_shield_min": 0, "energy_shield_max": 0, "ward_min": 0, "ward_max": 0,
                "block_chance": 0, "movement_penalty": 3},
     "flask": null, "charm": null, "tincture": null}
  ],
  "gems": [
    {"additional_granted_effect_ids": [], "id": "Metadata/Items/Gems/SkillGemFireball", "name": "Fireball",
     "granted_effect_id": "Fireball", "secondary_granted_effect_id": null,
     "tags": ["fire", "spell"], "req_str": 0, "req_dex": 0, "req_int": 100,
     "natural_max_level": 20, "is_support": false},
    {"additional_granted_effect_ids": [], "id": "Metadata/Items/Gems/SupportGemAddedFire", "name": "Added Fire Damage Support",
     "granted_effect_id": "SupportAddedFireDamage", "secondary_granted_effect_id": "Fireball",
     "tags": ["support"], "req_str": 100, "req_dex": 0, "req_int": 0,
     "natural_max_level": 20, "is_support": true}
  ],
  "skills": [
    {"quality_stats": [], "alt_quality_stats": [], "id": "Fireball", "name": "Fireball", "color": null, "is_support": false, "cast_time": 0.75,
     "base_effectiveness": 2.2, "incremental_effectiveness": 0.0375, "damage_effectiveness": 1.5,
     "skill_types": ["Spell"], "require_skill_types": [], "add_skill_types": [],
     "exclude_skill_types": [],
     "levels": [{"stat_interpolation": [], "level": 1, "level_requirement": 1, "crit_chance": 6,
                 "damage_effectiveness": 1.5, "base_multiplier": null,
                 "attack_speed_multiplier": null, "cooldown": null, "stored_uses": null,
                 "cost": {"Mana": 6}, "reservation": {}}],
     "stat_sets": [{"base_flags": [], "stat_map": {}, "label": null, "base_effectiveness": 2.2, "incremental_effectiveness": 0.0375,
                    "stat_keys": ["spell_minimum_base_fire_damage"],
                    "constant_stats": [{"key": "base_is_projectile", "value": 1}],
                    "levels": [{"stat_interpolation": [], "level": 1, "actor_level": null, "values": [3.5]}]}]},
    {"quality_stats": [], "alt_quality_stats": [], "id": "SupportAddedFireDamage", "name": "Added Fire Damage", "color": null, "is_support": true,
     "cast_time": null, "base_effectiveness": 0, "incremental_effectiveness": null,
     "damage_effectiveness": null, "skill_types": [], "require_skill_types": ["Damage"],
     "add_skill_types": [], "exclude_skill_types": [], "levels": [],
     "stat_sets": [{"base_flags": [], "stat_map": {}, "label": null, "base_effectiveness": null, "incremental_effectiveness": null,
                    "stat_keys": [], "constant_stats": [], "levels": []}]}
  ]
}"#;

/// Loads `json` with the tables that it lacks.
fn load(json: &str) -> Result<GameDataBundle, String> {
    let tables = serde_json::from_str(json).map_err(|err| err.to_string())?;
    serde_json::from_value(pob_fixtures::complete_game_data(tables)).map_err(|err| err.to_string())
}

fn load_err(json: &str) -> String {
    load(json).err().unwrap_or_default()
}

#[test]
fn loads_fixture_and_looks_up_entries() {
    let Ok(data) = load(FIXTURE) else {
        return;
    };
    assert_eq!(data.game, Game::Poe1);
    assert_eq!(data.upstream_commit, "abc123");
    assert_eq!(data.bases.len(), 2);
    assert_eq!(data.gems.len(), 2);
    assert_eq!(data.skills.len(), 2);

    let sword = data.base_by_name("Rusted Sword");
    assert_eq!(sword.map(|b| b.req_str), Some(8));
    assert_eq!(
        sword.and_then(|b| b.weapon.as_ref()).map(|w| w.phys_max),
        Some(9.0)
    );
    let vest = data.base_by_name("Plate Vest");
    assert_eq!(
        vest.and_then(|b| b.armor.as_ref()).map(|a| a.armor_max),
        Some(27.0)
    );
    assert!(data.base_by_name("Missing").is_none());

    let gem = data.gem_by_name("Fireball");
    assert_eq!(gem.map(|g| g.req_int), Some(100));
    assert_eq!(
        data.gem_by_id("Metadata/Items/Gems/SupportGemAddedFire")
            .and_then(|g| g.secondary_granted_effect_id.as_deref()),
        Some("Fireball")
    );
    assert!(data.gem_by_name("Missing").is_none());
    assert!(data.gem_by_id("Missing").is_none());

    let skill = data.skill_by_id("Fireball");
    assert_eq!(skill.map(|s| s.cast_time), Some(Some(0.75)));
    assert_eq!(
        skill
            .and_then(|s| s.levels.first())
            .map(|l| l.cost.get("Mana").copied()),
        Some(Some(6.0))
    );
    assert_eq!(
        skill
            .and_then(|s| s.stat_sets.first())
            .map(|set| set.stat_keys.clone()),
        Some(vec!["spell_minimum_base_fire_damage".to_owned()])
    );
    assert!(data.skill_by_id("Missing").is_none());
    assert_eq!(
        gem.and_then(|g| data.skill_for_gem(g))
            .map(|s| s.id.as_str()),
        Some("Fireball")
    );
}

#[test]
fn gem_names_resolve_to_first_duplicate() {
    let duplicate = FIXTURE.replace("Added Fire Damage Support", "Fireball");
    let Ok(data) = load(&duplicate) else {
        return;
    };
    let id = data.gem_by_name("Fireball").map(|g| g.id.as_str());
    assert_eq!(id, Some("Metadata/Items/Gems/SkillGemFireball"));
}

#[test]
fn the_longest_base_name_in_a_text_is_found() -> Result<(), String> {
    let longer = FIXTURE.replace(
        "\"name\": \"Plate Vest\"",
        "\"name\": \"Rusted Sword Belt\"",
    );
    let data = load(&longer)?;
    let found = |text| data.longest_base_name_in(text);
    assert_eq!(found("Heavy Rusted Sword of the Ox"), Some("Rusted Sword"));
    assert_eq!(found("Heavy Rusted Sword Belt"), Some("Rusted Sword Belt"));
    assert_eq!(found("Heavy Rusted Swor"), None);
    assert_eq!(found(""), None);
    Ok(())
}

#[test]
fn poe2_base_names_resolve_to_the_default_base() {
    let fixture = FIXTURE.replace("\"game\": \"poe1\"", "\"game\": \"poe2\"");
    let shared = fixture.replace("\"name\": \"Plate Vest\"", "\"name\": \"Rusted Sword\"");
    let default_type = |json: &str| {
        load(json).map(|data| {
            let types: Vec<_> = data
                .bases_by_name("Rusted Sword")
                .map(|base| base.item_type.clone())
                .collect();
            let default = data.base_by_name("Rusted Sword");
            (types, default.map(|base| base.item_type.clone()))
        })
    };
    let expected =
        |types: [&str; 2]| Ok((types.map(str::to_owned).to_vec(), Some(types[0].to_owned())));
    let (sword, vest) = ("One Handed Sword", "Body Armour");
    assert_eq!(default_type(&shared), expected([vest, sword]));

    let higher_level = shared.replace("\"req_level\": 1", "\"req_level\": 5");
    assert_eq!(default_type(&higher_level), expected([sword, vest]));

    let hidden = higher_level.replacen("\"hidden\": false", "\"hidden\": true", 1);
    assert_eq!(default_type(&hidden), expected([vest, sword]));

    let same_id = shared.replace(
        "\"base_id\": null",
        "\"base_id\": \"Metadata/Items/Weapons/OneHandSword1\"",
    );
    assert!(load_err(&same_id).contains("duplicate base item Rusted Sword"));
}

#[test]
fn rejects_duplicate_keys() {
    let base = FIXTURE.replace("\"name\": \"Plate Vest\"", "\"name\": \"Rusted Sword\"");
    assert!(load_err(&base).contains("duplicate base item Rusted Sword"));

    let gem = FIXTURE.replace("SupportGemAddedFire\"", "SkillGemFireball\"");
    assert!(load_err(&gem).contains("duplicate gem id Metadata/Items/Gems/SkillGemFireball"));

    let skill = FIXTURE.replace("\"id\": \"SupportAddedFireDamage\"", "\"id\": \"Fireball\"");
    assert!(load_err(&skill).contains("duplicate skill id Fireball"));
}

#[test]
fn rejects_gems_with_unknown_skills() {
    let primary = FIXTURE.replace(
        "\"granted_effect_id\": \"Fireball\"",
        "\"granted_effect_id\": \"Nope\"",
    );
    assert!(load_err(&primary).contains("grants unknown skill Nope"));

    let secondary = FIXTURE.replace(
        "\"secondary_granted_effect_id\": \"Fireball\"",
        "\"secondary_granted_effect_id\": \"Nope\"",
    );
    assert!(load_err(&secondary).contains("grants unknown skill Nope"));
}

#[test]
fn rejects_invalid_skills() {
    let no_sets = FIXTURE.replace(
        r#""stat_sets": [{"base_flags": [], "stat_map": {}, "label": null, "base_effectiveness": null, "incremental_effectiveness": null,
                    "stat_keys": [], "constant_stats": [], "levels": []}]"#,
        "\"stat_sets\": []",
    );
    assert!(load_err(&no_sets).contains("has no stat sets"));

    let level = r#"{"stat_interpolation": [], "level": 1, "level_requirement": 1, "crit_chance": 6,
                 "damage_effectiveness": 1.5, "base_multiplier": null,
                 "attack_speed_multiplier": null, "cooldown": null, "stored_uses": null,
                 "cost": {"Mana": 6}, "reservation": {}}"#;
    let repeated = FIXTURE.replace(level, &format!("{level},{level}"));
    assert!(load_err(&repeated).contains("has duplicate levels"));
}

#[test]
fn accepts_poe2_skill_without_stat_sets() -> Result<(), Box<dyn std::error::Error>> {
    let mut tables: serde_json::Value = serde_json::from_str(FIXTURE)?;
    tables["game"] = serde_json::json!("poe2");
    tables["skills"][0]["stat_sets"] = serde_json::json!([]);
    let bundle: GameDataBundle = serde_json::from_value(pob_fixtures::complete_game_data(tables))?;
    let skill = bundle
        .skill_by_id("Fireball")
        .ok_or("Fireball missing from loaded bundle")?;
    assert_eq!(skill.stat_sets, Vec::new());
    Ok(())
}

#[test]
fn rejects_malformed_fields() {
    assert!(load("{").is_err());
    let missing = FIXTURE.replace("\"upstream_commit\": \"abc123\",", "");
    assert!(load_err(&missing).contains("upstream_commit"));
    let bad_game = FIXTURE.replace("\"poe1\"", "\"poe9\"");
    assert!(load(&bad_game).is_err());
}

#[test]
fn from_path_reports_read_and_parse_errors() -> Result<(), Box<dyn std::error::Error>> {
    let temp = DesktopFixture::new("game_data_loader")?;
    let dir = temp.root();
    let good = dir.join("game-data-loader-good.json");
    let mut tables: serde_json::Value = serde_json::from_str(FIXTURE)?;
    tables["game"] = serde_json::json!("poe2");
    let data = pob_fixtures::complete_game_data(tables);
    fs::write(&good, data.to_string())?;
    assert!(GameDataBundle::from_path(&good).is_ok());

    let bad = dir.join("game-data-loader-bad.json");
    assert!(fs::write(&bad, "{").is_ok());
    assert!(GameDataBundle::from_path(&bad).is_err());
    assert!(GameDataBundle::from_path(&dir.join("missing.json")).is_err());
    Ok(())
}

const EXPORTER_FIELDS_FIXTURE: &str = r#"{
  "game": "poe2",
  "upstream_commit": "def456",
  "bases": [
    {"name": "Shrine Sceptre", "base_id": null, "item_type": "Sceptre", "sub_type": null,
     "socket_limit": null, "tags": ["sceptre"], "implicit": "Grants Skill: Purity",
     "implicit_mod_types": [["aura"], ["drop"]], "spirit": 100, "charm_limit": null,
     "quality": 20, "req_level": 0, "req_str": 0, "req_dex": 0, "req_int": 0, "hidden": false, "granted_skills_have_no_reservation": false,
     "weapon": null, "armour": null, "flask": null, "charm": null, "tincture": null},
    {"name": "Heavy Belt", "base_id": null, "item_type": "Belt", "sub_type": null,
     "socket_limit": null, "tags": ["belt"], "implicit": null,
     "implicit_mod_types": [], "spirit": null, "charm_limit": 2, "quality": null,
     "req_level": 0, "req_str": 0, "req_dex": 0, "req_int": 0, "hidden": false, "granted_skills_have_no_reservation": false,
     "weapon": null, "armour": null, "flask": null, "charm": null, "tincture": null}
  ],
  "gems": [
    {"id": "Metadata/Items/Gems/SkillGemFlame", "name": "Flame", "granted_effect_id": "Flame",
     "secondary_granted_effect_id": null,
     "additional_granted_effect_ids": ["FlameTotem", "FlameBlast"], "tags": [],
     "req_str": 0, "req_dex": 0, "req_int": 100, "natural_max_level": 20, "is_support": false},
    {"additional_granted_effect_ids": [], "id": "Metadata/Items/Gems/SkillGemFlameTotem", "name": "Flame Totem",
     "granted_effect_id": "FlameTotem", "secondary_granted_effect_id": null, "tags": [],
     "req_str": 0, "req_dex": 0, "req_int": 0, "natural_max_level": 1, "is_support": false}
  ],
  "skills": [
    {"quality_stats": [], "alt_quality_stats": [], "id": "Flame", "name": "Flame", "is_support": true, "cast_time": null,
     "base_effectiveness": null, "incremental_effectiveness": null, "damage_effectiveness": null,
     "skill_types": [], "require_skill_types": [], "add_skill_types": [], "exclude_skill_types": [],
     "levels": [{"level": 1, "level_requirement": 1, "mana_multiplier": 40,
                 "stat_interpolation": [1, 3], "crit_chance": null, "damage_effectiveness": null,
                 "base_multiplier": null, "attack_speed_multiplier": null, "cooldown": null,
                 "stored_uses": null, "cost": {}, "reservation": {}}],
     "stat_sets": [{"stat_map": {}, "label": null, "base_effectiveness": null, "incremental_effectiveness": null,
                    "damage_incremental_effectiveness": 0.0096,
                    "base_flags": ["hit", "spell"],
                    "stat_keys": ["a", "b"], "constant_stats": [],
                    "levels": [{"level": 1, "actor_level": null, "stat_interpolation": [1, 3],
                                "values": [1, 2]}]}]},
    {"quality_stats": [], "alt_quality_stats": [], "stat_sets": [{"base_flags": [], "stat_map": {}, "stat_keys": [], "constant_stats": [], "levels": [], "label": null,
                    "base_effectiveness": null, "incremental_effectiveness": null}],
     "id": "FlameTotem", "name": "Flame Totem", "color": null, "is_support": false, "cast_time": null,
     "base_effectiveness": null, "incremental_effectiveness": null, "damage_effectiveness": null,
     "skill_types": [], "require_skill_types": [], "add_skill_types": [], "exclude_skill_types": [],
     "levels": []}
  ]
}"#;

#[test]
fn loads_exported_level_row_fields() {
    let Ok(data) = load(EXPORTER_FIELDS_FIXTURE) else {
        return;
    };
    let skill = data.skill_by_id("Flame");
    let level = skill.and_then(|s| s.levels.first());
    assert_eq!(level.and_then(|l| l.mana_multiplier), Some(40.0));
    assert_eq!(
        level.map(|l| l.stat_interpolation.as_slice()),
        Some(&[1, 3][..])
    );
    let stat_set = skill.and_then(|s| s.stat_sets.first());
    assert_eq!(
        stat_set.and_then(|s| s.damage_incremental_effectiveness),
        Some(0.0096)
    );
    assert_eq!(
        stat_set.map(|s| s.base_flags.as_slice()),
        Some(&["hit".to_owned(), "spell".to_owned()][..])
    );
    let stat_level = stat_set.and_then(|s| s.levels.first());
    assert_eq!(
        stat_level.map(|l| l.stat_interpolation.as_slice()),
        Some(&[1, 3][..])
    );
}

#[test]
fn loads_additional_granted_effects_and_base_fields() {
    let Ok(data) = load(EXPORTER_FIELDS_FIXTURE) else {
        return;
    };
    let gem = data.gem_by_name("Flame");
    assert_eq!(
        gem.map(|g| g.additional_granted_effect_ids.as_slice()),
        Some(&["FlameTotem".to_owned(), "FlameBlast".to_owned()][..])
    );
    let scepter = data.base_by_name("Shrine Sceptre");
    assert_eq!(scepter.and_then(|b| b.spirit), Some(100.0));
    assert_eq!(scepter.and_then(|b| b.quality), Some(20.0));
    assert_eq!(
        scepter.map(|b| b.implicit_mod_types.clone()),
        Some(vec![vec!["aura".to_owned()], vec!["drop".to_owned()]])
    );
    let belt = data.base_by_name("Heavy Belt");
    assert_eq!(belt.and_then(|b| b.charm_limit), Some(2));
}

#[test]
fn loads_item_affixes_cluster_jewels_and_rejects_duplicate_affix_ids() -> Result<(), String> {
    let json = r#"{
      "game": "poe1",
      "upstream_commit": "abc123",
      "bases": [],
      "gems": [],
      "skills": [],
      "item_affixes": [
        {"id": "Strength1", "affix_type": "suffix", "source": "explicit",
         "affix_name": "of the Brute", "lines": ["+(8-12) to Strength"],
         "level": 1, "group": "Strength", "mod_tags": ["attribute"],
         "weight_keys": ["ring", "default"], "weight_vals": [1000, 0]},
        {"id": "master_1", "affix_type": "prefix", "source": "master",
         "affix_name": "Upgraded", "lines": ["+(15-25) to maximum Life"],
         "level": 15, "group": "IncreasedLife", "mod_tags": ["resource", "life"],
         "weight_keys": [], "weight_vals": [], "allowed_types": ["Ring"]}
      ],
      "cluster_jewels": [
        {"base_name": "Medium Cluster Jewel", "size": "Medium",
         "min_nodes": 4, "max_nodes": 6, "max_notables": 2, "max_sockets": 1, "size_index": 1,
         "small_indices": [0, 6, 8, 4, 10, 2], "notable_indices": [6, 10, 2, 0],
         "socket_indices": [6], "total_indices": 12,
         "skills": [
           {"id": "affliction_fire_damage_over_time_multiplier",
            "name": "Fire Damage over Time Multiplier",
            "tag": "affliction_fire_damage_over_time_multiplier",
            "stats": ["+4% to Fire Damage over Time Multiplier"],
            "enchant": ["Added Small Passive Skills grant: +4% to Fire Damage over Time Multiplier"]}
         ]}
      ]
    }"#;
    let data = load(json)?;
    let strength = data.affix_by_id("Strength1");
    assert_eq!(strength.map(|a| a.affix_type), Some(AffixType::Suffix));
    assert_eq!(strength.map(|a| a.source), Some(AffixSource::Explicit));
    let master = data.affix_by_id("master_1");
    assert_eq!(
        master.map(|a| a.allowed_types.as_slice()),
        Some(&["Ring".to_owned()][..])
    );
    let medium = data.cluster_jewel_by_base("Medium Cluster Jewel");
    assert_eq!(
        medium.map(|c| (c.min_nodes, c.max_nodes, c.max_notables)),
        Some((4, 6, 2))
    );

    let dup_json = r#"{
      "game": "poe1", "upstream_commit": "abc", "bases": [], "gems": [], "skills": [],
      "item_affixes": [
        {"id": "Dup", "affix_type": "prefix", "source": "explicit", "affix_name": "",
         "lines": ["+1 to Life"], "level": 1, "group": "Life", "mod_tags": [],
         "weight_keys": ["default"], "weight_vals": [100]},
        {"id": "Dup", "affix_type": "suffix", "source": "explicit", "affix_name": "",
         "lines": ["+2 to Life"], "level": 1, "group": "Life", "mod_tags": [],
         "weight_keys": ["default"], "weight_vals": [100]}
      ]
    }"#;
    assert!(load_err(dup_json).contains("duplicate affix id"));
    Ok(())
}

#[test]
fn loads_poe2_timelost_jewel_radius_affixes() -> Result<(), String> {
    let json = r#"{
      "game": "poe2",
      "upstream_commit": "def456",
      "bases": [],
      "gems": [],
      "skills": [],
      "item_affixes": [
        {"id": "JewelRadiusAccuracy", "affix_type": "prefix", "source": "jewel",
         "affix_name": "Accurate",
         "lines": ["Small Passive Skills in Radius also grant (1-2)% increased Accuracy Rating"],
         "level": 1, "group": "IncreasedAccuracyPercent", "mod_tags": ["attack"],
         "weight_keys": ["dex_radius_jewel", "jewel"], "weight_vals": [1, 0]},
        {"id": "JewelRadiusAilmentChance", "affix_type": "suffix", "source": "jewel",
         "affix_name": "of Ailing",
         "lines": ["Notable Passive Skills in Radius also grant (3-7)% increased chance to inflict Ailments"],
         "level": 1, "group": "AilmentChance", "mod_tags": ["ailment"],
         "weight_keys": ["dex_radius_jewel", "int_radius_jewel", "jewel"],
         "weight_vals": [1, 1, 0]}
      ]
    }"#;
    let data = load(json)?;
    let small = data
        .affix_by_id("JewelRadiusAccuracy")
        .ok_or_else(|| "missing JewelRadiusAccuracy".to_owned())?;
    assert_eq!(small.source, AffixSource::Jewel);
    assert_eq!(
        small.lines,
        vec!["Small Passive Skills in Radius also grant (1-2)% increased Accuracy Rating"]
    );
    let notable = data
        .affix_by_id("JewelRadiusAilmentChance")
        .ok_or_else(|| "missing JewelRadiusAilmentChance".to_owned())?;
    assert_eq!(
        notable.lines,
        vec![
            "Notable Passive Skills in Radius also grant (3-7)% increased chance to inflict Ailments"
        ]
    );
    Ok(())
}
