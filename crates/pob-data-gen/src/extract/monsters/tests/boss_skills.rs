//! Unit tests for `PoE` 1 boss skill extraction.

use std::collections::BTreeMap;

use pob_game_files::{ColumnType, DatTable, Value};

use super::super::boss_skills::extract_poe1_boss_skills_from_dat;
use super::super::source::{
    BossDirective, BossSkillDirective, BossSkillsSource, OldMethodDamage, OldMethodDamageEntry,
};
use super::{col, list, table};
use crate::extract::skills::dat::Dat;

fn build_boss_monster_tables() -> Result<BTreeMap<&'static str, DatTable>, String> {
    Ok(BTreeMap::from([
        (
            "Stats",
            table(
                &[col("Id", ColumnType::String)],
                &[vec![Value::String("global_always_hit".into())]],
            )?,
        ),
        (
            "Mods",
            table(
                &[
                    col("Id", ColumnType::String),
                    col("Stat1Value", ColumnType::Interval),
                ],
                &[
                    vec![
                        Value::String("MonsterUnique5".into()),
                        Value::Interval(70, 70),
                    ],
                    vec![
                        Value::String("MonsterUnique8".into()),
                        Value::Interval(33, 33),
                    ],
                ],
            )?,
        ),
        (
            "DefaultMonsterStats",
            table(
                &[col("Damage", ColumnType::Float)],
                &(0..85)
                    .map(|_| vec![Value::Float(100.0)])
                    .collect::<Vec<_>>(),
            )?,
        ),
        (
            "MonsterMapDifficulty",
            table(
                &[
                    col("AreaLevel", ColumnType::Int),
                    col("DamagePercentIncrease", ColumnType::Int),
                ],
                &[
                    vec![Value::Int(84), Value::Int(10)],
                    vec![Value::Int(85), Value::Int(21)],
                ],
            )?,
        ),
        (
            "MonsterTypes",
            table(
                &[col("DamageSpread", ColumnType::Int)],
                &[vec![Value::Int(20)]],
            )?,
        ),
        (
            "MonsterVarieties",
            table(
                &[
                    col("Id", ColumnType::String),
                    col("Type", ColumnType::Key),
                    col("DamageMultiplier", ColumnType::Int),
                    list("Mods", ColumnType::Key),
                ],
                &[vec![
                    Value::String("Metadata/Monsters/Boss".into()),
                    Value::Key(Some(0)),
                    Value::Int(100),
                    Value::List(vec![]),
                ]],
            )?,
        ),
    ]))
}

fn add_boss_skill_tables(tables: &mut BTreeMap<&'static str, DatTable>) -> Result<(), String> {
    tables.insert(
        "ActiveSkillType",
        table(
            &[col("Id", ColumnType::String)],
            &[vec![Value::String("Attack".into())]],
        )?,
    );
    tables.insert(
        "VirtualStatContextFlags",
        table(&[col("Id", ColumnType::String)], &[])?,
    );
    tables.insert(
        "ActiveSkills",
        table(
            &[
                list("SkillTypes", ColumnType::Key),
                list("StatContextFlags", ColumnType::Key),
            ],
            &[vec![
                Value::List(vec![Value::Key(Some(0))]),
                Value::List(vec![]),
            ]],
        )?,
    );
    tables.insert(
        "GrantedEffects",
        table(
            &[
                col("Id", ColumnType::String),
                col("CastTime", ColumnType::Int),
                col("ActiveSkill", ColumnType::Key),
            ],
            &[vec![
                Value::String("BossSlam".into()),
                Value::Int(2000),
                Value::Key(Some(0)),
            ]],
        )?,
    );
    tables.insert(
        "GrantedEffectStatSets",
        table(
            &[
                col("Id", ColumnType::String),
                list("ImplicitStats", ColumnType::Key),
                list("ConstantStats", ColumnType::Key),
                list("ConstantStatsValues", ColumnType::Int),
            ],
            &[vec![
                Value::String("BossSlam".into()),
                Value::List(vec![]),
                Value::List(vec![]),
                Value::List(vec![]),
            ]],
        )?,
    );
    tables.insert(
        "GrantedEffectStatSetsPerLevel",
        table(
            &[
                list("GrantedEffect", ColumnType::Key),
                col("AttackCritChance", ColumnType::Int),
                col("PlayerLevelReq", ColumnType::Float),
                list("AdditionalStats", ColumnType::Key),
                list("AdditionalStatsValues", ColumnType::Int),
                list("AdditionalBooleanStats", ColumnType::Key),
                list("FloatStats", ColumnType::Key),
                list("BaseResolvedValues", ColumnType::Int),
            ],
            &[
                vec![
                    Value::List(vec![Value::Key(Some(0))]),
                    Value::Int(0),
                    Value::Float(84.0),
                    Value::List(vec![]),
                    Value::List(vec![]),
                    Value::List(vec![]),
                    Value::List(vec![]),
                    Value::List(vec![]),
                ],
                vec![
                    Value::List(vec![Value::Key(Some(0))]),
                    Value::Int(0),
                    Value::Float(85.0),
                    Value::List(vec![]),
                    Value::List(vec![]),
                    Value::List(vec![Value::Key(Some(0))]),
                    Value::List(vec![]),
                    Value::List(vec![]),
                ],
            ],
        )?,
    );
    Ok(())
}

#[test]
fn extracts_poe1_boss_skill_old_method_with_uber_mods() -> Result<(), String> {
    let mut tables = build_boss_monster_tables()?;
    add_boss_skill_tables(&mut tables)?;
    let dat = Dat::from_tables(tables);

    let source = BossSkillsSource {
        bosses: vec![BossDirective {
            monster_id: "Metadata/Monsters/Boss".to_owned(),
            earlier_uber: false,
            map_boss: true,
            skills: vec![BossSkillDirective {
                name: "Boss Slam".to_owned(),
                granted_id: "BossSlam".to_owned(),
                granted_id2: None,
                granted_id_uber: None,
                skill_index: 1,
                skill_index_uber: Some(2),
                extra_damage_mult: 1.0,
                stages: None,
                speed_mult: Some(5000),
                old_method: Some(OldMethodDamage {
                    damage: BTreeMap::from([(
                        "Physical".to_owned(),
                        OldMethodDamageEntry {
                            base: 1000.0,
                            range_percent: 0.0,
                        },
                    )]),
                    uber_damage_mult_percent: None,
                }),
                uber_enemy_mods: vec![],
            }],
        }],
    };

    let result = extract_poe1_boss_skills_from_dat(&dat, &source)?;
    let slam = result
        .get("Boss Slam")
        .ok_or_else(|| "missing Boss Slam".to_owned())?;
    assert_eq!(slam.base.damage_type, "Melee");
    assert!((slam.base.speed - 1000.0).abs() < f64::EPSILON);
    assert_eq!(slam.base.crit_chance, Some(0.0));
    assert_eq!(slam.base.enemy_mods, []);
    assert_eq!(slam.uber.enemy_mods.len(), 1);
    assert_eq!(slam.uber.enemy_mods[0].name, "CannotBeEvaded");
    let phys = slam.base.damage.get("Physical").ok_or("missing Physical")?;
    assert!((phys.lowest - 8.8).abs() < 1e-9);
    assert!((phys.per_roll_percent - 0.044).abs() < 1e-9);
    let uber_phys = slam
        .uber
        .damage
        .get("Physical")
        .ok_or("missing uber Physical")?;
    assert!((uber_phys.lowest - 9.68).abs() < 1e-9);
    Ok(())
}
