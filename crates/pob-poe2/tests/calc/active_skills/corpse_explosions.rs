//! Explosions of corpses and of the enemies that the player kills, which deal a part of the life
//! of a monster of the enemy level.

use super::{skill_data, spell};
use crate::common::builders::num;
use crate::common::{gem_slot, standard_constants};
use pob_core::build_xml::BuildDocument;
use pob_data_gen::constants::Poe2Constants;
use pob_data_gen::game_data::GameDataBundle;
use pob_data_gen::tree::PassiveTreeData;
use pob_poe2::calc::{CalcOutput, Poe2GameData, calculate_build, with_granted_groups};
use serde_json::{Value, json};

/// Calculates `skill` against enemies with 2000 life.
fn eval(skill: &Value) -> Result<CalcOutput, String> {
    let mut constants = standard_constants()?;
    constants.monster_tables.life =
        serde_json::from_value(json!([2000.0])).map_err(|e| e.to_string())?;
    let tree = serde_json::from_value(json!({
        "mastery_effects": {}, "game": "poe2", "tree_version": "0_5", "upstream_commit": "t",
        "groups": [], "nodes": [], "classes": [crate::common::builders::sorceress_class()]
    }))
    .map_err(|e| e.to_string())?;
    let tables = json!({
        "game": "poe2", "upstream_commit": "t", "gems": [], "bases": [], "skills": [skill]
    });
    let data = serde_json::from_value(pob_fixtures::complete_game_data(tables))
        .map_err(|e| e.to_string())?;
    let xml = format!(
        "<PathOfBuilding2><Build level=\"1\" className=\"Sorceress\" mainSocketGroup=\"1\"/>\
         <Skills>{}</Skills></PathOfBuilding2>",
        gem_slot("ExplodeTest", false)
    );
    let doc = BuildDocument::parse(&xml).map_err(|e| e.to_string())?;
    Ok(calculate_build(&doc, &tree, &data, &constants).output)
}

#[test]
fn explosion_adds_a_part_of_the_corpse_life_as_physical_damage() -> Result<(), String> {
    let mods = [
        skill_data("explodeCorpse", &json!(true)),
        skill_data("corpseExplosionLifeMultiplier", &json!(0.1)),
    ];
    let out = eval(&spell("ExplodeTest", &[], &mods))?;
    assert_eq!(num(&out, "PhysicalMinBase")?, 200.0);
    assert_eq!(num(&out, "PhysicalMaxBase")?, 200.0);
    assert_eq!(num(&out, "FireMinBase")?, 10.0);
    Ok(())
}

#[test]
fn explosion_has_the_damage_type_of_the_skill() -> Result<(), String> {
    let mods = [
        skill_data("explodeCorpse", &json!(true)),
        skill_data("corpseExplosionDamageType", &json!("Fire")),
        skill_data("corpseExplosionLifeMultiplier", &json!(0.05)),
    ];
    let out = eval(&spell("ExplodeTest", &[], &mods))?;
    assert_eq!(num(&out, "FireMinBase")?, 110.0);
    assert_eq!(num(&out, "PhysicalMinBase")?, 0.0);
    Ok(())
}

/// The skill of the explosions of killed enemies (`EnemyExplode`, `Data/Skills/other.lua:21138`).
fn enemy_explode() -> Value {
    let set = |label: &str, chance_is_hit_chance: bool| {
        let mut mods = vec![
            skill_data("showAverage", &json!(true)),
            skill_data("corpseExplosionLifeMultiplier", &json!(0)),
            skill_data("explodeCorpse", &json!(true)),
        ];
        if chance_is_hit_chance {
            mods.push(skill_data("hitChanceIsExplodeChance", &json!(true)));
        }
        json!({ "label": label, "base_flags": ["area", "monsterExplode"], "base_mods": mods,
                "stat_map": {}, "stat_keys": [], "constant_stats": [],
                "levels": [{ "level": 1, "actor_level": null, "stat_interpolation": [], "values": [] }] })
    };
    json!({
        "id": "EnemyExplode", "name": "On Kill Monster Explosion", "is_support": false,
        "cast_time": 0, "skill_types": ["Damage", "Area"], "require_skill_types": [],
        "add_skill_types": [], "exclude_skill_types": [], "quality_stats": [],
        "alt_quality_stats": [], "damage_effectiveness": 0,
        "levels": [{ "level": 1, "level_requirement": 1, "base_multiplier": 1,
                     "damage_effectiveness": 0, "stat_interpolation": [], "cost": {},
                     "reservation": {} }],
        "stat_sets": [
            set("This Source Only", true),
            set("This Source Only, Ignoring Chance", false),
            set("Average of All Sources", false)
        ]
    })
}

/// The build data of a build with the passives `nodes`, against enemies with 2000 life. Passives
/// 2 and 3 let killed enemies explode. `skills` are the `<Skill>` elements of the build, and
/// `config` the inputs of its configuration.
fn explosion_build(
    nodes: &str,
    skills: &str,
    config: &str,
) -> Result<
    (
        BuildDocument,
        PassiveTreeData,
        GameDataBundle,
        Poe2Constants,
    ),
    String,
> {
    let mut constants = standard_constants()?;
    constants.monster_tables.life =
        serde_json::from_value(json!([2000.0])).map_err(|e| e.to_string())?;
    let node = |id: u32, stats: &[&str]| {
        json!({ "mastery_effect_ids": [], "unlock_nodes": [], "free_allocate": false, "id": id, "name": format!("N{id}"), "kind": "notable",
                "stats": stats, "in_edges": [], "out_edges": [], "grant_passive_points": 0 })
    };
    let tree = serde_json::from_value(json!({
        "mastery_effects": {}, "game": "poe2", "tree_version": "0_5", "upstream_commit": "t",
        "groups": [], "classes": [crate::common::builders::sorceress_class()],
        "nodes": [
            node(1, &[]),
            node(2, &["Enemies you Kill have a 50% chance to Explode, dealing a tenth of their maximum Life as Fire Damage"]),
            node(3, &["Enemies you Kill have a 100% chance to Explode, dealing a quarter of their maximum Life as Fire Damage"])
        ]
    }))
    .map_err(|e| e.to_string())?;
    let tables = json!({
        "game": "poe2", "upstream_commit": "t", "gems": [], "bases": [], "skills": [enemy_explode()]
    });
    let data = serde_json::from_value(pob_fixtures::complete_game_data(tables))
        .map_err(|e| e.to_string())?;
    let xml = format!(
        r#"<PathOfBuilding2><Build level="1" className="Sorceress" mainSocketGroup="1"/>
        <Tree activeSpec="1"><Spec classId="7" nodes="{nodes}"/></Tree><Skills>{skills}</Skills>
        <Config activeConfigSet="1"><ConfigSet id="1"><Input name="enemyFireResist" number="0"/>{config}</ConfigSet></Config></PathOfBuilding2>"#
    );
    let doc = BuildDocument::parse(&xml).map_err(|e| e.to_string())?;
    Ok((doc, tree, data, constants))
}

/// The explosion gems of the build, after upstream adds the groups that the build grants.
fn explosion_gems(nodes: &str, config: &str) -> Result<Vec<String>, String> {
    let (doc, tree, data, constants) =
        explosion_build(nodes, r#"<Skill enabled="true"/>"#, config)?;
    let game = Poe2GameData {
        tree: &tree,
        data: &data,
        constants: &constants,
        conquest_source: None,
    };
    let granted = with_granted_groups(&doc, &game).unwrap_or(doc);
    let groups = &granted.skill_sets[0].groups;
    Ok(groups
        .iter()
        .filter(|group| group.label.as_deref() == Some("On Kill Monster Explosion"))
        .flat_map(|group| &group.gems)
        .filter_map(|gem| gem.skill_id.clone())
        .collect())
}

/// Calculates a build whose main group is a saved explosion group, with its skill `main_skill`.
fn eval_explosion(main_skill: u32) -> Result<CalcOutput, String> {
    let saved = format!(
        r#"<Skill source="Explode" enabled="true" mainActiveSkill="{main_skill}"><Gem skillId="EnemyExplode" level="1" enabled="true"/></Skill>"#
    );
    let (doc, tree, data, constants) = explosion_build("1,2,3", &saved, "")?;
    Ok(calculate_build(&doc, &tree, &data, &constants).output)
}

#[test]
fn passives_that_let_enemies_explode_get_one_explosion_gem_each() -> Result<(), String> {
    let explode = || vec!["EnemyExplode".to_owned()];
    assert_eq!(
        explosion_gems("1,2,3", "")?,
        [explode(), explode()].concat()
    );
    assert_eq!(explosion_gems("1,2", "")?, explode());
    // Upstream counts passives and items, and no custom modifier.
    let config = r#"<Input name="customMods" string="Enemies you Kill have a 50% chance to Explode, dealing a tenth of their maximum Life as Fire Damage"/>"#;
    assert_eq!(explosion_gems("1", config)?, Vec::<String>::new());
    Ok(())
}

#[test]
fn killed_enemy_explodes_with_the_chance_of_the_source_of_the_gem() -> Result<(), String> {
    let first = eval_explosion(1)?;
    assert_eq!(num(&first, "FireMinBase")?, 200.0);
    assert_eq!(num(&first, "ExplodeChance")?, 50.0);
    assert_eq!(num(&first, "HitChance")?, 50.0);
    let hit = num(&first, "AverageHit")?;
    assert_eq!(num(&first, "AverageDamage")?, hit / 2.0);
    assert!((num(&first, "AverageHitToMonsterLifePercentage")? - hit / 20.0).abs() < 1e-9);
    // The saved group keeps its settings and gets the gems of the sources.
    let second = eval_explosion(2)?;
    assert_eq!(num(&second, "FireMinBase")?, 500.0);
    assert_eq!(num(&second, "ExplodeChance")?, 100.0);
    assert_eq!(num(&second, "HitChance")?, 100.0);
    Ok(())
}

#[test]
fn an_explosion_group_without_a_source_leaves_the_build() -> Result<(), String> {
    // The main group is a saved explosion group, and no passive lets enemies explode any more.
    // Upstream does not mark the group, so it removes it, and the number of the removed main
    // group then selects the last group (`CalcSetup.lua:2031`, `:2132-2159`).
    let skills = r#"<Skill enabled="true"/>
        <Skill source="Explode" enabled="true"><Gem skillId="EnemyExplode" level="1" enabled="true"/></Skill>"#;
    let (mut doc, tree, data, constants) = explosion_build("1", skills, "")?;
    doc.meta.main_socket_group = 2;
    let game = Poe2GameData {
        tree: &tree,
        data: &data,
        constants: &constants,
        conquest_source: None,
    };
    let synced = with_granted_groups(&doc, &game).ok_or("no group changes")?;
    assert_eq!(synced.skill_sets[0].groups.len(), 1);
    assert_eq!(synced.meta.main_socket_group, 1);
    let out = calculate_build(&doc, &tree, &data, &constants).output;
    assert_eq!(out.number("ExplodeChance"), None);
    Ok(())
}
