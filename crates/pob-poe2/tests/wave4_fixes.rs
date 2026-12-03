//! Regression tests for `rev-phase4-wave4` `PoE` 2 findings `2.1`–`2.11`.

use serde_json::{Map, Value, json};

fn map_entry(name: &str, mod_type: &str, key: Option<&str>, flags: u64) -> Value {
    let val = key.map_or(Value::Null, |k| json!({ "key": k }));
    let m = json!({
        "name": name, "mod_type": mod_type, "value": val,
        "flags": flags, "keyword_flags": 0, "tags": []
    });
    json!({
        "mods": [m], "groups": [], "div": null, "mult": null,
        "value": null, "base": null, "skill_flag": null
    })
}

fn wave4_constants() -> Result<pob_data_gen::constants::GameConstantsBundle, String> {
    let entries = [
        ("min_fire", "SkillData", "LIST", Some("FireMin"), 0),
        ("max_fire", "SkillData", "LIST", Some("FireMax"), 0),
        ("min_phys", "SkillData", "LIST", Some("PhysicalMin"), 0),
        ("max_phys", "SkillData", "LIST", Some("PhysicalMax"), 0),
        ("fire_dot", "SkillData", "LIST", Some("FireDot"), 0),
        ("dot_dur", "SkillData", "LIST", Some("duration"), 0),
        ("dot_debuff", "SkillData", "LIST", Some("debuff"), 0),
        ("dot_is_spell", "SkillData", "LIST", Some("dotIsSpell"), 0),
        ("dot_stack", "DotCanStack", "FLAG", None, 0),
        ("ailment_dur_inc", "DamagingAilmentDuration", "INC", None, 0),
        ("dur_base", "Duration", "BASE", None, 0),
        ("dur_inc", "Duration", "INC", None, 0),
        ("spell_inc", "Damage", "INC", None, 2),
        ("area_more", "Damage", "MORE", None, 512),
        ("proj_inc", "Damage", "INC", None, 1024),
        ("hit_inc", "Damage", "INC", None, 64),
    ];
    let mut map = Map::new();
    for (stat, name, kind, key, flags) in entries {
        map.insert(stat.to_owned(), map_entry(name, kind, key, flags));
    }
    let bundle = json!({
        "game": "poe2", "upstream_commit": "test",
        "character_constants": { "base_critical_strike_damage_bonus": 100.0 },
        "monster_constants": { "maximum_physical_damage_reduction_%": 90.0 },
        "game_constants": { "SkillDamageBaseEffectiveness": 1.0, "IgniteChanceMultiplier": 20.0, "BaseShockMagnitude": 20.0 },
        "misc_constants": { "NegArmourDmgBonusCap": 100.0, "ServerTickRate": 30.303_030_303_030_3, "ehpCalcMaxDamage": 100_000_000.0, "ehpCalcMaxIterationsToCalc": 50.0, "ehpCalcSpeedUp": 8.0 },
        "monster_tables": { "monsterAilmentThresholdTable": [100.0, 100.0], "monsterArmourTable": [1000.0, 1000.0], "monsterDamageTable": [100.0, 100.0] },
        "skill_stat_map": Value::Object(map)
    });
    serde_json::from_value(bundle).map_err(|e| e.to_string())
}

fn eval_build(
    skills: &Value,
    bases: &Value,
    items: &str,
    skill_block: &str,
    config_block: &str,
) -> Result<pob_poe2::calc::CalcOutput, String> {
    let tree_json = r#"{"game":"poe2","tree_version":"0_5","upstream_commit":"t","groups":[],"nodes":[{"id":1,"name":"R","kind":"normal","stats":[],"in_edges":[],"out_edges":[],"grant_passive_points":0}],"classes":[{"id":7,"name":"Sorceress","start_node":1,"ascendancies":[],"base_str":7,"base_dex":7,"base_int":15}]}"#;
    let tree: pob_data_gen::tree::PassiveTreeData =
        serde_json::from_str(tree_json).map_err(|e| e.to_string())?;
    let mut data_map = Map::new();
    data_map.insert("game".into(), json!("poe2"));
    data_map.insert("upstream_commit".into(), json!("t"));
    data_map.insert("gems".into(), json!([]));
    data_map.insert("bases".into(), bases.clone());
    data_map.insert("skills".into(), skills.clone());
    let data: pob_data_gen::game_data::GameDataBundle =
        serde_json::from_value(Value::Object(data_map)).map_err(|e| e.to_string())?;
    let xml = format!(
        "<PathOfBuilding2><Build level=\"1\" className=\"Sorceress\" mainSocketGroup=\"1\"/>\
         <Tree activeSpec=\"1\"><Spec classId=\"7\" nodes=\"\"/></Tree>{items}\
         <Skills>{skill_block}</Skills>\
         <Config activeConfigSet=\"1\"><ConfigSet id=\"1\">{config_block}</ConfigSet></Config>\
         </PathOfBuilding2>"
    );
    let doc = pob_core::build_xml::BuildDocument::parse(&xml).map_err(|e| e.to_string())?;
    Ok(
        pob_poe2::calc::calculate_build_with_constants(&doc, &tree, &data, &wave4_constants()?)
            .output,
    )
}

fn eval_simple(
    skills: &Value,
    skill_block: &str,
    cfg: &str,
) -> Result<pob_poe2::calc::CalcOutput, String> {
    eval_build(skills, &json!([]), "", skill_block, cfg)
}

fn eval_cfg(cfg: &str) -> Result<pob_poe2::calc::CalcOutput, String> {
    eval_simple(&json!([]), "", cfg)
}

fn gem_slot(skill_id: &str, global: bool) -> String {
    let extra = if global {
        r#" enableGlobal1="true""#
    } else {
        ""
    };
    let head = if global {
        r#"<Skill enabled="true">"#
    } else {
        r#"<Skill mainActiveSkill="1" enabled="true">"#
    };
    format!(
        r#"{head}<Gem nameSpec="{skill_id}" skillId="{skill_id}" level="1" enabled="true"{extra}/></Skill>"#
    )
}

fn skill_with_stat_map(
    id: &str,
    cast_time: Option<f64>,
    types: &[&str],
    base_flags: &[&str],
    constants: &Value,
    stat_map: &Value,
) -> Value {
    let empty: std::collections::BTreeMap<String, f64> = std::collections::BTreeMap::new();
    json!({
        "id": id, "name": id, "is_support": false, "cast_time": cast_time,
        "base_effectiveness": null, "incremental_effectiveness": null, "damage_effectiveness": null,
        "skill_types": types, "require_skill_types": [],
        "add_skill_types": [], "exclude_skill_types": [],
        "levels": [{ "level": 1, "level_requirement": 1, "cost": empty, "reservation": empty }],
        "stat_sets": [{
            "label": null, "base_flags": base_flags, "stat_keys": [],
            "constant_stats": constants, "stat_map": stat_map,
            "levels": [{ "level": 1, "actor_level": 1.0, "stat_interpolation": [], "values": [] }]
        }]
    })
}

fn skill_def(
    id: &str,
    cast_time: Option<f64>,
    types: &[&str],
    base_flags: &[&str],
    constants: &Value,
) -> Value {
    skill_with_stat_map(id, cast_time, types, base_flags, constants, &json!({}))
}

fn fire_spell(id: &str, min: f64, max: f64) -> Value {
    skill_def(
        id,
        Some(1.0),
        &["Spell", "Damage", "Fire"],
        &["spell", "hit"],
        &json!([{ "key": "min_fire", "value": min }, { "key": "max_fire", "value": max }]),
    )
}

fn global_mod_skill(
    id: &str,
    types: &[&str],
    stat: (&str, f64),
    target: (&str, &str, Option<f64>),
    effect: (&str, &str),
) -> Value {
    let tag = json!({ "type": "GlobalEffect", "effectType": effect.0, "effectName": effect.1 });
    let mapped = json!({
        "mods": [{ "name": target.0, "mod_type": target.1, "value": target.2,
            "flags": 0, "keyword_flags": 0, "tags": [tag] }],
        "groups": [], "div": null, "mult": null, "value": null, "base": null, "skill_flag": null
    });
    skill_with_stat_map(
        id,
        Some(0.5),
        types,
        &["spell"],
        &json!([{ "key": stat.0, "value": stat.1 }]),
        &json!({ stat.0: mapped }),
    )
}

#[test]
fn f2_1_generic_skill_dot_duration_precedence_debuff_and_tick_ceil() -> Result<(), String> {
    let stats = json!([
        { "key": "fire_dot", "value": 100.0 }, { "key": "dot_stack", "value": 1.0 },
        { "key": "dot_dur", "value": 1.0 }, { "key": "dur_base", "value": 1.0 },
        { "key": "dur_inc", "value": 50.0 }, { "key": "dot_debuff", "value": 1.0 }
    ]);
    let skills = json!([skill_def(
        "DotDur",
        Some(1.0),
        &["Spell", "Damage"],
        &["spell"],
        &stats
    )]);
    let cfg = r#"<Input name="enemyFireResist" number="0"/><Input name="enemyArmour" number="0"/><Input name="customMods" string="25% faster expiry of buffs on enemy" />"#;
    let out = eval_simple(&skills, &gem_slot("DotDur", false), cfg)?;
    // (1.0 + 1.0) * 1.5 = 3.0s; ceil to 1/0.033 = 30.3030303 -> 3.003s.
    let tick = 30.303_030_303_030_3_f64;
    let expected = 100.0 * ((3.0 * tick).ceil() / tick);
    let total_dot = out.number("TotalDot").ok_or("no TotalDot")?;
    assert!((total_dot - expected).abs() < 1e-6, "total_dot={total_dot}");
    Ok(())
}

#[test]
fn f2_2_generic_skill_dot_strips_flags_and_dot_taken_spell() -> Result<(), String> {
    let s1 = skill_def(
        "DotNoSpell",
        Some(1.0),
        &["Spell", "Area", "Projectile", "Damage"],
        &["spell", "area", "projectile", "hit"],
        &json!([
            { "key": "fire_dot", "value": 100.0 }, { "key": "spell_inc", "value": 100.0 },
            { "key": "area_more", "value": 50.0 }, { "key": "proj_inc", "value": 50.0 },
            { "key": "hit_inc", "value": 50.0 }
        ]),
    );
    let s2 = skill_def(
        "DotWithSpell",
        Some(1.0),
        &["Spell", "Damage"],
        &["spell", "hit"],
        &json!([
            { "key": "fire_dot", "value": 100.0 }, { "key": "dot_is_spell", "value": 1.0 },
            { "key": "spell_inc", "value": 100.0 }, { "key": "hit_inc", "value": 50.0 }
        ]),
    );
    let skills = json!([s1, s2]);
    let cfg = r#"<Input name="enemyFireResist" number="0"/><Input name="enemyArmour" number="0"/><Input name="conditionEnemyUnnerved" boolean="true"/>"#;
    assert_eq!(
        eval_simple(&skills, &gem_slot("DotNoSpell", false), cfg)?.number("TotalDotInstance"),
        Some(100.0)
    );
    // dotIsSpell enables player Spell scaling, while dotTakenCfg strips SPELL (no Unnerved).
    assert_eq!(
        eval_simple(&skills, &gem_slot("DotWithSpell", false), cfg)?.number("TotalDotInstance"),
        Some(200.0)
    );
    Ok(())
}

#[test]
fn f2_3_ailment_roll_average_shifts_toward_max_when_overstacked() -> Result<(), String> {
    let skills = json!([skill_def(
        "WideIgnite",
        Some(1.0),
        &["Spell", "Damage", "Fire"],
        &["spell", "hit"],
        &json!([
            { "key": "min_fire", "value": 100.0 },
            { "key": "max_fire", "value": 300.0 },
            { "key": "ailment_dur_inc", "value": 150.0 }
        ]),
    )]);
    // Hit avg 200 -> 40% ignite, dur 10s -> 4.0 stacks -> roll_avg = 4/5 = 0.8 -> 260 -> 52 DPS.
    let cfg = r#"<Input name="enemyFireResist" number="0"/><Input name="enemyArmour" number="0"/>"#;
    let out = eval_simple(&skills, &gem_slot("WideIgnite", false), cfg)?;
    assert_eq!(out.number("IgniteRollAverage"), Some(80.0));
    let ignite_dps = out.number("IgniteDPS").ok_or("no IgniteDPS")?;
    assert!((ignite_dps - 52.0).abs() < 1e-6, "ignite_dps={ignite_dps}");
    Ok(())
}

#[test]
fn f2_4_number_of_hits_to_die_accelerates_and_caps_at_max_damage() -> Result<(), String> {
    let base_cfg = r#"<Input name="enemyIsBoss" string="None"/><Input name="enemyFireDamage" number="0"/><Input name="enemyColdDamage" number="0"/><Input name="enemyLightningDamage" number="0"/><Input name="enemyChaosDamage" number="0"/><Input name="enemyPhysicalDamage" number="1"/><Input name="enemyCritChance" number="0"/>"#;
    let high_hp = eval_cfg(&format!(
        r#"{base_cfg}<Input name="customMods" string="+9960 to maximum Life&#10;50% of Physical Damage from Hits taken as Fire Damage"/>"#
    ))?;
    // Life ~ 10000; 1.3 dmg per hit -> > 5000 hits (exceeds old 1000 cap).
    let hits = high_hp
        .number("NumberOfDamagingHits")
        .ok_or("no NumberOfDamagingHits")?;
    assert!(hits > 5000.0, "hits={hits}");

    let inf_out = eval_cfg(
        r#"<Input name="enemyIsBoss" string="None"/><Input name="enemyFireDamage" number="0"/><Input name="enemyColdDamage" number="0"/><Input name="enemyLightningDamage" number="0"/><Input name="enemyChaosDamage" number="0"/><Input name="enemyPhysicalDamage" number="1000"/><Input name="enemyCritChance" number="0"/><Input name="customMods" string="90% additional Physical Damage Reduction&#10;+100000000 to maximum Life"/>"#,
    )?;
    assert_eq!(inf_out.number("NumberOfDamagingHits"), None);
    assert_eq!(inf_out.number("TotalEHP"), None);
    Ok(())
}

#[test]
fn f2_5_hit_chance_zero_acc_accuracy_output_and_spell_enemy_block() -> Result<(), String> {
    let bases = json!([{
        "name": "Sword", "item_type": "One Hand Sword", "tags": [],
        "req_level": 1, "req_str": 0, "req_dex": 0, "req_int": 0, "hidden": false,
        "weapon": {
            "phys_min": 10, "phys_max": 10, "fire_min": 0, "fire_max": 0,
            "cold_min": 0, "cold_max": 0, "lightning_min": 0, "lightning_max": 0,
            "chaos_min": 0, "chaos_max": 0, "crit_chance_base": 5.0,
            "attack_rate_base": 1.0, "range": 10
        }
    }]);
    let skills = json!([
        skill_def(
            "Atk",
            None,
            &["Attack", "Melee"],
            &["attack", "melee", "hit"],
            &json!([])
        ),
        fire_spell("Spl", 100.0, 100.0)
    ]);
    let items = r#"<Items activeItemSet="1"><Item id="1">Rarity: Normal
Sword
Sword</Item><ItemSet id="1"><Slot name="Weapon 1" itemId="1"/></ItemSet></Items>"#;
    let atk_skill = gem_slot("Atk", false);
    let atk_zero = eval_build(
        &skills,
        &bases,
        items,
        &atk_skill,
        r#"<Input name="enemyEvasion" number="0"/><Input name="customMods" string="100% less Accuracy Rating"/>"#,
    )?;
    assert_eq!(atk_zero.number("Accuracy"), Some(0.0));
    assert_eq!(atk_zero.number("AccuracyHitChance"), Some(100.0));
    assert!(atk_zero.number("HitChance").is_some_and(f64::is_finite));

    let atk_ev = eval_build(
        &skills,
        &bases,
        items,
        &atk_skill,
        r#"<Input name="enemyEvasion" number="500"/><Input name="customMods" string="100% less Accuracy Rating"/>"#,
    )?;
    assert_eq!(atk_ev.number("AccuracyHitChance"), Some(5.0));

    let spell_block = eval_simple(
        &skills,
        &gem_slot("Spl", false),
        r#"<Input name="enemyBlockChance" number="25"/>"#,
    )?;
    assert_eq!(spell_block.number("AccuracyHitChance"), Some(100.0));
    assert_eq!(spell_block.number("HitChance"), Some(75.0));
    Ok(())
}

#[test]
fn f2_6_interpolated_stat_value_uses_actor_level_regardless_of_levels_len() -> Result<(), String> {
    let skills = json!([{
        "id": "ShortLevelsSpell", "name": "ShortLevelsSpell", "is_support": false, "cast_time": 1.0,
        "base_effectiveness": null, "incremental_effectiveness": null, "damage_effectiveness": null,
        "skill_types": ["Spell", "Damage", "Fire"], "require_skill_types": [],
        "add_skill_types": [], "exclude_skill_types": [],
        "levels": [{ "level": 1, "level_requirement": 1, "cost": {}, "reservation": {} }],
        "stat_sets": [{
            "label": null, "base_effectiveness": 1.0,
            "incremental_effectiveness": 0.1, "damage_incremental_effectiveness": 0.0,
            "base_flags": ["spell", "hit"], "stat_keys": ["min_fire", "max_fire"],
            "constant_stats": [],
            "levels": [{ "level": 1, "actor_level": 11.0, "stat_interpolation": [3, 3], "values": [10.0, 10.0] }]
        }]
    }]);
    let out = eval_simple(&skills, &gem_slot("ShortLevelsSpell", false), "")?;
    // actor_level=11 -> (1 + 0.1 * 10) * 10 = 20.0 (not 10.0 from level_requirement=1).
    assert_eq!(out.number("FireMinBase"), Some(20.0));
    Ok(())
}

#[test]
fn f2_7_broken_enemy_armour_zero_and_neg_armour_cap_100() -> Result<(), String> {
    let phys_skill = skill_def(
        "PhysSpell",
        Some(1.0),
        &["Spell", "Damage", "Physical"],
        &["spell", "hit"],
        &json!([{ "key": "min_phys", "value": 100.0 }, { "key": "max_phys", "value": 100.0 }]),
    );
    let broken = eval_simple(
        &json!([phys_skill]),
        &gem_slot("PhysSpell", false),
        r#"<Input name="enemyIsBoss" string="Pinnacle"/><Input name="enemyArmour" number="500"/><Input name="conditionEnemyArmourBroken" boolean="true"/><Input name="multiplierArmourBreak" number="5000"/>"#,
    )?;
    assert_eq!(broken.number("AverageHit"), Some(100.0));

    let mut neg = skill_with_stat_map(
        "PhysNeg",
        Some(1.0),
        &["Spell", "Damage", "Physical"],
        &["spell", "hit"],
        &json!([
            { "key": "min_phys", "value": 100.0 }, { "key": "max_phys", "value": 100.0 },
            { "key": "neg_pdr", "value": 1.0 }
        ]),
        &json!({ "neg_pdr": map_entry("EnemyPhysicalDamageReduction", "BASE", None, 0) }),
    );
    neg["stat_sets"][0]["stat_map"]["neg_pdr"]["mods"][0]["value"] = json!(-100.0);
    let neg_out = eval_simple(
        &json!([neg]),
        &gem_slot("PhysNeg", false),
        r#"<Input name="enemyIsBoss" string="None"/><Input name="enemyArmour" number="0"/>"#,
    )?;
    assert_eq!(neg_out.number("AverageHit"), Some(200.0));
    Ok(())
}

#[test]
fn f2_8_curse_and_mark_limits_and_curse_effect_on_self() -> Result<(), String> {
    let mut hex_a = global_mod_skill(
        "HexA",
        &["Spell", "AppliesCurse", "Aura"],
        ("hex_a_res", 1.0),
        ("FireResist", "BASE", Some(-100.0)),
        ("Curse", "Hex A"),
    );
    hex_a["stat_sets"][0]["constant_stats"] =
        json!([{ "key": "hex_a_res", "value": 1.0 }, { "key": "aura_eff", "value": 20.0 }]);
    hex_a["stat_sets"][0]["stat_map"]["aura_eff"] = map_entry("AuraEffect", "INC", None, 0);
    let hex_b = global_mod_skill(
        "HexB",
        &["Spell", "AppliesCurse"],
        ("hex_b_taken", 1.0),
        ("DamageTaken", "INC", Some(50.0)),
        ("Curse", "Hex B"),
    );
    let mark_m = global_mod_skill(
        "MarkM",
        &["Spell", "Mark", "AppliesCurse"],
        ("mark_taken", 1.0),
        ("DamageTaken", "INC", Some(20.0)),
        ("Curse", "Mark M"),
    );
    let slots = format!(
        "{}{}{}{}",
        gem_slot("FireHit", false),
        gem_slot("HexA", true),
        gem_slot("HexB", true),
        gem_slot("MarkM", true),
    );
    let out = eval_simple(
        &json!([fire_spell("FireHit", 100.0, 100.0), hex_a, hex_b, mark_m]),
        &slots,
        r#"<Input name="enemyIsBoss" string="Pinnacle"/><Input name="enemyFireResist" number="50"/>"#,
    )?;
    // HexA (-60% res -> -10% total -> 1.1x) + MarkM (+20% -> 1.2x), HexB skipped by limit=1.
    let hit = out.number("AverageHit").ok_or("no AverageHit")?;
    assert!((hit - 132.0).abs() < 1e-6, "hit={hit}");
    Ok(())
}

#[test]
fn f2_9_and_f2_10_shock_magnitude_cap_and_exposure_max() -> Result<(), String> {
    let bolt = fire_spell("FireBolt", 100.0, 100.0);
    let shock_skills = format!(
        "{}{}",
        gem_slot("FireBolt", false),
        gem_slot("ShockMagBuff", true)
    );
    for (mag, cfg, expected) in [
        (
            50.0,
            r#"<Input name="enemyIsBoss" string="None"/><Input name="enemyFireResist" number="0"/><Input name="conditionEnemyShocked" boolean="true"/><Input name="conditionShockEffect" number="25"/>"#,
            130.0,
        ),
        (
            600.0,
            r#"<Input name="enemyIsBoss" string="None"/><Input name="enemyFireResist" number="0"/><Input name="conditionEnemyShocked" boolean="true"/>"#,
            200.0,
        ),
    ] {
        let buff = global_mod_skill(
            "ShockMagBuff",
            &["Spell"],
            ("shock_mag", mag),
            ("EnemyShockMagnitude", "INC", None),
            ("Buff", "Shock Mag"),
        );
        let out = eval_simple(&json!([bolt, buff]), &shock_skills, cfg)?;
        assert!((out.number("AverageHit").ok_or("no hit")? - expected).abs() < 1e-6);
    }

    let exp_debuff = global_mod_skill(
        "FireExpDebuff",
        &["Spell"],
        ("debuff_fire_exp", 25.0),
        ("FireExposure", "BASE", None),
        ("Debuff", "Fire Exposure"),
    );
    let exp_slots = format!(
        "{}{}",
        gem_slot("FireBolt", false),
        gem_slot("FireExpDebuff", true)
    );
    let exp_out = eval_simple(
        &json!([bolt, exp_debuff]),
        &exp_slots,
        r#"<Input name="enemyIsBoss" string="None"/><Input name="enemyFireResist" number="50"/><Input name="conditionEnemyFireExposure" boolean="true"/>"#,
    )?;
    // 50% resist - max(20, 25)% = 25% resist -> 75.0 dmg (would be 95.0 if summed).
    assert!((exp_out.number("AverageHit").ok_or("no hit")? - 75.0).abs() < 1e-6);
    Ok(())
}

#[test]
fn f2_11_max_hit_overwhelm_cap_taken_as_and_enemy_damage_mult() -> Result<(), String> {
    // 1) (armour_dr + flat) capped at 90% before subtracting 20% overwhelm -> 70% PDR.
    let ovw_out = eval_cfg(
        r#"<Input name="enemyIsBoss" string="None"/><Input name="enemyPhysicalDamage" number="10"/><Input name="enemyCritChance" number="0"/><Input name="enemyPhysicalOverwhelm" number="20"/><Input name="customMods" string="+100000 to Armour&#10;40% additional Physical Damage Reduction"/>"#,
    )?;
    assert_eq!(ovw_out.number("PhysicalDamageReduction"), Some(70.0));

    // 2) enemyDamageMult (Delirious 100% -> 1.3x) divides PhysicalMaximumHitTaken by 1.3.
    let del_out = eval_cfg(
        r#"<Input name="enemyIsBoss" string="None"/><Input name="enemyCritChance" number="0"/><Input name="deliriousPercentage" string="100Percent"/>"#,
    )?;
    let life = del_out.number("Life").ok_or("no Life")?;
    assert_eq!(
        del_out.number("PhysicalMaximumHitTaken"),
        Some((life / 1.3).round())
    );

    // 3) DamageTakenAs uses destination pool (50% Phys taken as Fire with 75% FireResist).
    let conv_out = eval_cfg(
        r#"<Input name="enemyIsBoss" string="None"/><Input name="enemyCritChance" number="0"/><Input name="customMods" string="50% of Physical Damage from Hits taken as Fire Damage&#10;+135% to Fire Resistance"/>"#,
    )?;
    let conv_life = conv_out.number("Life").ok_or("no Life")?;
    let conv_max = conv_out
        .number("PhysicalMaximumHitTaken")
        .ok_or("no PhysicalMaximumHitTaken")?;
    assert!(
        (conv_max - (conv_life / 0.625)).abs() <= 2.0,
        "conv_max={conv_max}"
    );
    Ok(())
}
