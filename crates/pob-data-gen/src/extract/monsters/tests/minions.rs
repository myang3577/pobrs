//! Unit tests for `PoE` 1 and `PoE` 2 minion and spectre extraction.

use std::collections::{BTreeMap, HashSet};

use pob_core::Game;
use pob_game_files::{ColumnType, DatTable, Value};
use serde_json::json;

use super::super::minions::extract_minions_from_dat;
use super::super::object_template::ObjectTemplateReader;
use super::super::source::{MinionDirective, MinionSourceFile, MinionSources};
use super::{col, list, table, with_test_files};
use crate::constants::{SkillStatMapping, StatModTemplate};
use crate::extract::skills::dat::Dat;
use crate::game_data::{MinionDef, MonsterCategory};

fn build_poe1_mods_table() -> Result<DatTable, String> {
    let mut cols = vec![col("Id", ColumnType::String)];
    for idx in 1..=6 {
        cols.push(col(&format!("Stat{idx}"), ColumnType::Key));
    }
    for idx in 1..=6 {
        cols.push(col(&format!("Stat{idx}Value"), ColumnType::Interval));
    }
    let mut row = vec![Value::String("MonsterSpeedAndDamageFixupLarge".into())];
    row.push(Value::Key(Some(0)));
    row.extend((2..=6).map(|_| Value::Key(None)));
    row.push(Value::Interval(120, 120));
    row.extend((2..=6).map(|_| Value::Interval(0, 0)));
    table(&cols, &[row])
}

fn build_poe1_varieties_table() -> Result<DatTable, String> {
    table(
        &[
            col("Id", ColumnType::String),
            col("Name", ColumnType::String),
            col("Type", ColumnType::Key),
            col("MovementSpeed", ColumnType::Int),
            col("MaximumAttackRange", ColumnType::Int),
            col("ObjectType", ColumnType::String),
            list("Mods", ColumnType::Key),
            list("SpecialMods", ColumnType::Key),
            list("Tags", ColumnType::Key),
            list("GrantedEffects", ColumnType::Key),
            col("DamageMultiplier", ColumnType::Int),
            col("LifeMultiplier", ColumnType::Int),
            col("AttackDuration", ColumnType::Int),
            col("MainHandItemClass", ColumnType::Key),
            col("MonsterCategory", ColumnType::Key),
        ],
        &[vec![
            Value::String("Metadata/Monsters/TestBeast".into()),
            Value::String("Test Beast".into()),
            Value::Key(Some(0)),
            Value::Int(35),
            Value::Int(12),
            Value::String("Metadata/Monsters/Monster".into()),
            Value::List(vec![Value::Key(Some(0))]),
            Value::List(vec![]),
            Value::List(vec![Value::Key(Some(0)), Value::Key(Some(1))]),
            Value::List(vec![Value::Key(Some(0))]),
            Value::Int(150),
            Value::Int(200),
            Value::Int(1250),
            Value::Key(Some(0)),
            Value::Key(Some(0)),
        ]],
    )
}

fn build_poe1_monster_tables() -> Result<BTreeMap<&'static str, DatTable>, String> {
    let varieties = build_poe1_varieties_table()?;
    Ok(BTreeMap::from([
        (
            "Stats",
            table(
                &[col("Id", ColumnType::String)],
                &[vec![Value::String(
                    "life_regeneration_rate_per_minute_%".into(),
                )]],
            )?,
        ),
        ("Mods", build_poe1_mods_table()?),
        (
            "Tags",
            table(
                &[col("Id", ColumnType::String)],
                &[
                    vec![Value::String("beast".into())],
                    vec![Value::String("ignored".into())],
                    vec![Value::String("map".into())],
                ],
            )?,
        ),
        (
            "ItemClasses",
            table(
                &[col("Id", ColumnType::String)],
                &[vec![Value::String("Sceptre".into())]],
            )?,
        ),
        (
            "MonsterResistances",
            table(
                &[
                    col("FireMerciless", ColumnType::Int),
                    col("ColdMerciless", ColumnType::Int),
                    col("LightningMerciless", ColumnType::Int),
                    col("ChaosMerciless", ColumnType::Int),
                ],
                &[vec![
                    Value::Int(40),
                    Value::Int(30),
                    Value::Int(20),
                    Value::Int(10),
                ]],
            )?,
        ),
        (
            "MonsterTypes",
            table(
                &[
                    col("Armour", ColumnType::Int),
                    col("Evasion", ColumnType::Int),
                    col("EnergyShield", ColumnType::Int),
                    col("DamageSpread", ColumnType::Int),
                    col("Resistances", ColumnType::Key),
                    col("AltLife1", ColumnType::Bool),
                    col("AltLife2", ColumnType::Bool),
                    col("BaseDamageIgnoresAttackSpeed", ColumnType::Bool),
                ],
                &[vec![
                    Value::Int(100),
                    Value::Int(0),
                    Value::Int(50),
                    Value::Int(20),
                    Value::Key(Some(0)),
                    Value::Bool(true),
                    Value::Bool(false),
                    Value::Bool(true),
                ]],
            )?,
        ),
        (
            "MonsterCategories",
            table(
                &[col("Name", ColumnType::String)],
                &[vec![Value::String("Beast".into())]],
            )?,
        ),
        (
            "GrantedEffects",
            table(
                &[col("Id", ColumnType::String)],
                &[
                    vec![Value::String("Melee".into())],
                    vec![Value::String("ExtraSkill".into())],
                ],
            )?,
        ),
        ("MonsterVarieties", varieties),
    ]))
}

fn add_poe1_spawn_tables(tables: &mut BTreeMap<&'static str, DatTable>) -> Result<(), String> {
    tables.insert(
        "WorldAreas",
        table(
            &[
                col("Id", ColumnType::String),
                col("Name", ColumnType::String),
                col("Act", ColumnType::Int),
                list("Tags", ColumnType::Key),
            ],
            &[
                vec![
                    Value::String("1_1_2".into()),
                    Value::String("The Coast".into()),
                    Value::Int(1),
                    Value::List(vec![]),
                ],
                vec![
                    Value::String("MapWorldsStrand".into()),
                    Value::String("Strand".into()),
                    Value::Int(11),
                    Value::List(vec![Value::Key(Some(2))]),
                ],
            ],
        )?,
    );
    tables.insert(
        "MonsterPacks",
        table(
            &[
                col("Id", ColumnType::String),
                list("WorldAreas", ColumnType::Key),
                list("BossMonster_MonsterVarietiesKeys", ColumnType::Key),
            ],
            &[vec![
                Value::String("Pack1".into()),
                Value::List(vec![Value::Key(Some(0))]),
                Value::List(vec![]),
            ]],
        )?,
    );
    tables.insert(
        "MonsterPackEntries",
        table(
            &[
                col("MonsterPacksKey", ColumnType::Key),
                col("MonsterVarietiesKey", ColumnType::Key),
            ],
            &[vec![Value::Key(Some(0)), Value::Key(Some(0))]],
        )?,
    );
    tables.insert(
        "Maps",
        table(
            &[
                list("MonsterPacksKey", ColumnType::Key),
                col("Regular_WorldAreasKey", ColumnType::Key),
                col("Unique_WorldAreasKey", ColumnType::Key),
            ],
            &[vec![
                Value::List(vec![Value::Key(Some(0))]),
                Value::Key(Some(1)),
                Value::Key(None),
            ]],
        )?,
    );
    tables.insert(
        "SpectreOverrides",
        table(
            &[
                col("Monster", ColumnType::Key),
                col("Spectre", ColumnType::Key),
            ],
            &[],
        )?,
    );
    tables.insert(
        "ItemisedCorpse",
        table(
            &[col("Monster", ColumnType::Key)],
            &[vec![Value::Key(Some(0))]],
        )?,
    );
    Ok(())
}

/// Sources with one `PoE` 1 spectre directive for `TestBeast` that adds `extra_skill`.
fn test_beast_sources(extra_skill: &str) -> MinionSources {
    MinionSources {
        minions: MinionSourceFile {
            path: "minions.json".into(),
            entries: vec![],
            custom: BTreeMap::new(),
        },
        spectres: MinionSourceFile {
            path: "spectres.json".into(),
            entries: vec![MinionDirective {
                id: None,
                variety_id: "Metadata/Monsters/TestBeast".to_owned(),
                limit: None,
                hostile: false,
                recommended_spectre: true,
                recommended_beast: false,
                extra_skills: vec![extra_skill.to_owned()],
                extra_mods: vec![],
            }],
            custom: BTreeMap::new(),
        },
    }
}

/// The `TestBeast` spectre extracted with one stat map entry for the stat of its mod, whose
/// value is 120.
fn extract_test_beast(
    template: StatModTemplate,
    div: Option<f64>,
) -> Result<BTreeMap<String, MinionDef>, String> {
    let mut tables = build_poe1_monster_tables()?;
    add_poe1_spawn_tables(&mut tables)?;
    let dat = Dat::from_tables(tables);
    let sources = test_beast_sources("ExtraSkill");
    let stat_map = BTreeMap::from([(
        "life_regeneration_rate_per_minute_%".to_owned(),
        SkillStatMapping {
            mods: vec![template],
            groups: vec![],
            div,
            mult: None,
            value: None,
            base: None,
            skill_flag: None,
            fake_hit_ailment: None,
        },
    )]);
    with_test_files("test-beast-tpl", &[], |files| {
        let mut reader = ObjectTemplateReader::new(files);
        extract_minions_from_dat(
            Game::Poe1,
            &dat,
            &mut reader,
            &sources,
            &stat_map,
            &HashSet::new(),
        )
    })
}

#[test]
fn extracts_poe1_spectre_with_stats_corpse_and_spawns() -> Result<(), String> {
    let template = StatModTemplate {
        name: "LifeRegenPercent".to_owned(),
        mod_type: "BASE".to_owned(),
        value: serde_json::Value::Null,
        flags: 0,
        keyword_flags: 0,
        tags: vec![],
    };
    let extracted = extract_test_beast(template, Some(60.0))?;
    let beast = extracted
        .get("Metadata/Monsters/TestBeast")
        .ok_or_else(|| "missing extracted spectre".to_owned())?;
    assert_eq!(beast.name, "Test Beast");
    assert!((beast.life - 2.0).abs() < f64::EPSILON);
    assert_eq!(beast.energy_shield, Some(0.5));
    assert_eq!(beast.armor, Some(1.0));
    assert_eq!(beast.evasion, None);
    assert_eq!(beast.life_scaling.as_deref(), Some("AltLife1"));
    assert_eq!(beast.damage_fixup, Some(0.22));
    assert_eq!(beast.weapon_type.as_deref(), Some("One Handed Mace"));
    assert_eq!(beast.monster_tags, vec!["beast"]);
    assert_eq!(beast.skill_list, vec!["Melee", "ExtraSkill"]);
    assert_eq!(beast.mod_list.len(), 1);
    assert_eq!(beast.mod_list[0].value, json!(2));
    let monster = beast
        .monster
        .as_ref()
        .ok_or_else(|| "missing monster metadata".to_owned())?;
    assert_eq!(monster.category, MonsterCategory::Beast);
    assert!(monster.recommended_specter);
    assert!(monster.itemized_corpse);
    assert_eq!(
        monster.spawn_locations,
        vec!["Strand (Map)", "The Coast (Act 1)"]
    );
    Ok(())
}

#[test]
fn a_spectre_skill_must_be_a_granted_effect_or_a_template_skill() -> Result<(), String> {
    let mut tables = build_poe1_monster_tables()?;
    add_poe1_spawn_tables(&mut tables)?;
    let dat = Dat::from_tables(tables);
    let extract = |skill: &str| {
        let sources = test_beast_sources(skill);
        with_test_files("spectre-skill", &[], |files| {
            let mut reader = ObjectTemplateReader::new(files);
            extract_minions_from_dat(
                Game::Poe1,
                &dat,
                &mut reader,
                &sources,
                &BTreeMap::new(),
                &HashSet::from(["TemplateSkill".to_owned()]),
            )
        })
    };
    let extracted = extract("TemplateSkill")?;
    let beast = extracted
        .get("Metadata/Monsters/TestBeast")
        .ok_or("missing extracted spectre")?;
    assert_eq!(beast.skill_list, vec!["Melee", "TemplateSkill"]);
    let Err(err) = extract("MissingSkill") else {
        return Err("an unknown extra skill must fail".to_owned());
    };
    assert_eq!(
        err,
        "spectres.json: entry 'Metadata/Monsters/TestBeast': unknown skill 'MissingSkill': no \
         GrantedEffects row and no skill template"
    );
    Ok(())
}

#[test]
fn a_skill_data_mod_of_the_stat_map_takes_the_stat_value() -> Result<(), String> {
    // Upstream maps `active_skill_attack_speed_+%_final` to `skill("attackSpeedFinal", nil)`.
    let template = StatModTemplate {
        name: "SkillData".to_owned(),
        mod_type: "LIST".to_owned(),
        value: json!({ "key": "attackSpeedFinal" }),
        flags: 0,
        keyword_flags: 0,
        tags: vec![],
    };
    let extracted = extract_test_beast(template, None)?;
    let beast = extracted
        .get("Metadata/Monsters/TestBeast")
        .ok_or("missing extracted spectre")?;
    assert_eq!(beast.mod_list.len(), 1);
    assert_eq!(
        beast.mod_list[0].value,
        json!({ "key": "attackSpeedFinal", "value": 120 })
    );
    Ok(())
}
