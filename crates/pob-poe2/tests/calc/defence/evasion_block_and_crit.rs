//! Block, evasion, deflection, crit override, and dual-wield ailment outputs.

use pob_poe2::calc::CalcOutput;
use serde_json::{Map, Value, json};

fn build_constants(cap: f64) -> Result<pob_data_gen::constants::GameConstantsBundle, String> {
    let mut sm = Map::new();
    for (stat, name, kind, key, val) in [
        ("phys_min", "SkillData", "LIST", Some("PhysicalMin"), None),
        ("phys_max", "SkillData", "LIST", Some("PhysicalMax"), None),
        ("cold_min", "SkillData", "LIST", Some("ColdMin"), None),
        ("cold_max", "SkillData", "LIST", Some("ColdMax"), None),
        ("fire_min", "SkillData", "LIST", Some("FireMin"), None),
        ("fire_max", "SkillData", "LIST", Some("FireMax"), None),
        ("fire_dot", "SkillData", "LIST", Some("FireDot"), None),
        ("bleed_stack", "BleedCanStack", "FLAG", None, None),
        ("bleed_max", "BleedStacks", "BASE", None, Some(4.0)),
        ("poison_stack", "PoisonCanStack", "FLAG", None, None),
        ("poison_max", "PoisonStacks", "BASE", None, Some(4.0)),
        ("ignite_stack", "IgniteCanStack", "FLAG", None, None),
        ("ignite_max", "IgniteStacks", "BASE", None, Some(4.0)),
        ("bleed_ch", "BleedChance", "BASE", None, Some(100.0)),
        ("poison_ch", "PoisonChance", "BASE", None, Some(100.0)),
        ("crit_ov_100", "CritChance", "OVERRIDE", None, Some(100.0)),
        ("crit_ov_50", "CritChance", "OVERRIDE", None, Some(50.0)),
        (
            "crit_base_20",
            "CritChanceBase",
            "OVERRIDE",
            None,
            Some(20.0),
        ),
        ("crit_lucky", "CritChanceLucky", "FLAG", None, None),
        (
            "crit_cull_20",
            "CriticalCullPercent",
            "OVERRIDE",
            None,
            Some(20.0),
        ),
        (
            "chill_dur_50",
            "EnemyChillDuration",
            "INC",
            None,
            Some(50.0),
        ),
    ] {
        let value = key
            .map(|k| json!({ "key": k }))
            .or_else(|| val.map(|v| json!(v)))
            .unwrap_or(Value::Null);
        let mod_obj = json!({ "name": name, "mod_type": kind, "value": value, "flags": 0, "keyword_flags": 0, "tags": [] });
        sm.insert(stat.to_owned(), json!({ "mods": [mod_obj], "groups": [], "div": null, "mult": null, "value": null, "base": null, "skill_flag": null }));
    }
    let bundle = json!({
        "game": "poe2", "upstream_commit": "p1p2",
        "character_constants": { "base_critical_strike_damage_bonus": 100.0 },
        "monster_constants": { "maximum_physical_damage_reduction_%": 90.0 },
        "game_constants": {
            "SkillDamageBaseEffectiveness": 1.0, "IgniteChanceMultiplier": 20.0,
            "ShockChanceMultiplier": 25.0, "ChillEffectMultiplier": 100.0,
            "BaseShockDuration": 8.0, "BaseChillDuration": 8.0,
            "CullingStrikeNormalThreshold": 35.0, "CullingStrikeRareThreshold": 10.0, "CullingStrikeUniqueThreshold": 5.0
        },
        "misc_constants": {
            "DeflectionChanceCap": cap, "DeflectEffect": 40.0, "DotDpsCap": 1000.0,
            "ServerTickRate": 30.303_030_303_030_3,
            "ehpCalcMaxDamage": 100_000_000.0, "ehpCalcMaxIterationsToCalc": 50.0, "ehpCalcSpeedUp": 8.0
        },
        "monster_tables": {
            "monsterAilmentThresholdTable": [100.0, 100.0], "monsterAccuracyTable": [100.0, 100.0],
            "monsterArmourTable": [0.0, 0.0], "monsterDamageTable": [100.0, 100.0]
        },
        "skill_stat_map": Value::Object(sm)
    });
    serde_json::from_value(bundle).map_err(|e| e.to_string())
}

fn eval_xml(
    skills: &[Value],
    bases: &[Value],
    items_xml: &str,
    skill_xml: &str,
    cfg_xml: &str,
    cap: f64,
) -> Result<CalcOutput, String> {
    let tree: pob_data_gen::tree::PassiveTreeData = serde_json::from_str(
        r#"{"mastery_effects": {}, "game":"poe2","tree_version":"0_5","upstream_commit":"t","groups":[],"nodes":[{"mastery_effect_ids": [], "id":1,"name":"R","kind":"normal","stats":[],"in_edges":[],"out_edges":[],"grant_passive_points":0}],"classes":[{"id":7,"name":"Sorceress","start_node":1,"ascendancies":[],"base_str":7,"base_dex":7,"base_int":15}]}"#,
    ).map_err(|e| e.to_string())?;
    let data: pob_data_gen::game_data::GameDataBundle =
        serde_json::from_value(pob_fixtures::complete_game_data(json!({
            "game": "poe2", "upstream_commit": "t", "gems": [], "bases": bases, "skills": skills
        })))
        .map_err(|e| e.to_string())?;
    let xml = format!(
        "<PathOfBuilding2><Build level=\"1\" className=\"Sorceress\" mainSocketGroup=\"1\"/><Tree activeSpec=\"1\"><Spec classId=\"7\" nodes=\"\"/></Tree>{items_xml}<Skills>{skill_xml}</Skills><Config activeConfigSet=\"1\"><ConfigSet id=\"1\">{cfg_xml}</ConfigSet></Config></PathOfBuilding2>"
    );
    let doc = pob_core::build_xml::BuildDocument::parse(&xml).map_err(|e| e.to_string())?;
    Ok(
        pob_poe2::calc::calculate_build_with_constants(&doc, &tree, &data, &build_constants(cap)?)
            .output,
    )
}

fn run(skills: &[Value], skill_xml: &str, cfg_xml: &str) -> Result<CalcOutput, String> {
    eval_xml(skills, &[], "", skill_xml, cfg_xml, 95.0)
}

fn mk_skill_map(
    id: &str,
    cast: Option<f64>,
    types: &[&str],
    flags: &[&str],
    stats: &[(&str, f64)],
    stat_map: &Value,
) -> Value {
    let cs: Vec<Value> = stats
        .iter()
        .map(|(k, v)| json!({ "key": k, "value": v }))
        .collect();
    json!({
        "quality_stats": [], "alt_quality_stats": [],
        "id": id, "name": id, "is_support": false, "cast_time": cast,
        "base_effectiveness": null, "incremental_effectiveness": null, "damage_effectiveness": null,
        "skill_types": types, "require_skill_types": [], "add_skill_types": [], "exclude_skill_types": [],
        "levels": [{ "stat_interpolation": [], "level": 1, "level_requirement": 1, "cost": {}, "reservation": {} }],
        "stat_sets": [{ "label": null, "base_flags": flags, "stat_keys": [], "constant_stats": cs, "stat_map": stat_map, "levels": [{ "level": 1, "actor_level": 1.0, "stat_interpolation": [], "values": [] }] }]
    })
}

fn sk(id: &str, cast: Option<f64>, types: &[&str], flags: &[&str], stats: &[(&str, f64)]) -> Value {
    mk_skill_map(id, cast, types, flags, stats, &json!({}))
}

fn fb(id: &str, flags_to_grant: &[&str]) -> Value {
    let mut sm = Map::new();
    let mut cs = Vec::new();
    for (idx, flag_name) in flags_to_grant.iter().enumerate() {
        let key = format!("k_{idx}");
        let tag = json!({ "type": "GlobalEffect", "effectType": "Buff", "effectName": id });
        sm.insert(key.clone(), json!({
            "mods": [{ "name": flag_name, "mod_type": "FLAG", "value": true, "flags": 0, "keyword_flags": 0, "tags": [tag] }],
            "groups": [], "div": null, "mult": null, "value": null, "base": null, "skill_flag": null
        }));
        cs.push((key, 1.0));
    }
    let pairs: Vec<(&str, f64)> = cs.iter().map(|(k, v)| (k.as_str(), *v)).collect();
    mk_skill_map(
        id,
        Some(0.5),
        &["Spell"],
        &["spell"],
        &pairs,
        &Value::Object(sm),
    )
}

fn mg(id: &str, full: bool) -> String {
    let f = if full { "true" } else { "false" };
    format!(
        r#"<Skill mainActiveSkill="1" enabled="true" includeInFullDPS="{f}"><Gem nameSpec="{id}" skillId="{id}" level="1" enabled="true"/></Skill>"#
    )
}

fn bg(id: &str) -> String {
    format!(
        r#"<Skill enabled="true"><Gem nameSpec="{id}" skillId="{id}" level="1" enabled="true" enableGlobal1="true"/></Skill>"#
    )
}

fn mk_weapon(
    name: &str,
    kind: &str,
    phys: u32,
    fire: u32,
    cold: u32,
    light: u32,
    reload: Option<f64>,
) -> Value {
    let mut w = json!({
        "phys_min": phys, "phys_max": phys, "fire_min": fire, "fire_max": fire,
        "cold_min": cold, "cold_max": cold, "lightning_min": light, "lightning_max": light,
        "chaos_min": 0, "chaos_max": 0, "crit_chance_base": 0.0, "attack_rate_base": 1.0, "range": 10
    });
    if let Some(rt) = reload {
        w["reload_time_base"] = json!(rt);
    }
    json!({ "implicit_mod_types": [], "name": name, "item_type": kind, "tags": [], "req_level": 1, "req_str": 0, "req_dex": 0, "req_int": 0, "hidden": false, "weapon": w })
}

#[test]
fn deflection_chance_lucky_effect_max_hit_and_ehp() -> Result<(), String> {
    let no_eva = [fb("NoEva", &["CannotEvade"])];
    let gem = bg("NoEva");
    let base_cfg = r#"<Input name="enemyIsBoss" string="None"/><Input name="enemyFireDamage" number="0"/><Input name="enemyColdDamage" number="0"/><Input name="enemyLightningDamage" number="0"/><Input name="enemyChaosDamage" number="0"/><Input name="enemyPhysicalDamage" number="10"/><Input name="enemyCritChance" number="0"/>"#;
    let normal_cfg = format!(
        r#"{base_cfg}<Input name="customMods" string="+1000 to Evasion Rating&#10;Gain Deflection Rating equal to 50% of Evasion Rating&#10;Prevent +10% of Damage from Deflected Hits"/>"#
    );
    let normal = run(&no_eva, &gem, &normal_cfg)?;
    // Base evasion 7 + 1000 = 1007 -> 50% = 503.5; 100/(100+503.5*0.12)*150-50 = 43.504 -> 56%.
    assert_eq!(normal.number("DeflectionRating"), Some(503.5));
    assert_eq!(normal.number("DeflectChance"), Some(56.0));
    assert_eq!(normal.number("DeflectEffect"), Some(50.0));

    let no_deflect = run(&no_eva, &gem, base_cfg)?;
    assert_eq!(
        normal.number("PhysicalMaximumHitTaken"),
        no_deflect.number("PhysicalMaximumHitTaken")
    );
    assert!(normal.number("TotalEHP") > no_deflect.number("TotalEHP"));

    let lucky_cfg = format!(
        r#"{base_cfg}<Input name="customMods" string="+1000 to Evasion Rating&#10;Gain Deflection Rating equal to 50% of Evasion Rating&#10;Chance to Deflect is Lucky"/>"#
    );
    let lucky = run(&no_eva, &gem, &lucky_cfg)?;
    let expected_lucky = (1.0 - (1.0 - 0.56) * (1.0 - 0.56)) * 100.0;
    assert!(
        (lucky.number("DeflectChance").ok_or("no DeflectChance")? - expected_lucky).abs() < 1e-9
    );

    let full_cfg = format!(
        r#"{base_cfg}<Input name="customMods" string="+100000 to Deflection Rating&#10;Prevent +10% of Damage from Deflected Hits"/>"#
    );
    let full = eval_xml(&no_eva, &[], "", &gem, &full_cfg, 100.0)?;
    assert_eq!(full.number("DeflectChance"), Some(100.0));
    let base_max = no_deflect
        .number("PhysicalMaximumHitTaken")
        .ok_or("no base max")?;
    let full_max = full
        .number("PhysicalMaximumHitTaken")
        .ok_or("no full max")?;
    assert!((full_max - base_max * 2.0).abs() <= 1.0);
    Ok(())
}

#[test]
fn block_no_early_return_spell_max_and_independent_cannot_block() -> Result<(), String> {
    let b1 = fb(
        "BlockRecent",
        &[
            "MaxBlockIfNotBlockedRecently",
            "SpellBlockChanceIsBlockChance",
        ],
    );
    let cfg1 = r#"<Input name="customMods" string="+10% to maximum Block Chance"/>"#;
    let max_recent = run(&[b1], &bg("BlockRecent"), cfg1)?;
    assert_eq!(max_recent.number("BlockChanceMax"), Some(60.0));
    assert_eq!(max_recent.number("SpellBlockChanceMax"), Some(60.0));
    assert_eq!(max_recent.number("EffectiveBlockChance"), Some(60.0));
    assert_eq!(max_recent.number("EffectiveSpellBlockChance"), Some(60.0));

    let b2 = fb("NoBlock", &["CannotBlockAttacks", "CannotBlockSpells"]);
    let cfg2 = r#"<Input name="customMods" string="+30% to Block chance&#10;+25% to chance to Block Spell Damage"/>"#;
    let disabled = run(&[b2], &bg("NoBlock"), cfg2)?;
    assert_eq!(disabled.number("EffectiveBlockChance"), Some(0.0));
    assert_eq!(disabled.number("EffectiveSpellBlockChance"), Some(0.0));
    Ok(())
}

#[test]
fn crossbow_local_reload_speed_scales_weapon_reload_time() -> Result<(), String> {
    let xbow = mk_weapon("Test Crossbow", "Crossbow", 10, 0, 0, 0, Some(2.0));
    let skill = sk(
        "BoltShot",
        None,
        &["Attack", "Projectile", "CrossbowSkill"],
        &["attack", "projectile", "hit"],
        &[],
    );
    let items = "<Items activeItemSet=\"1\"><Item id=\"1\">Rarity: Rare\nCross\nTest Crossbow\n50% increased Attack Speed\n100% increased Reload Speed</Item><ItemSet id=\"1\"><Slot name=\"Weapon 1\" itemId=\"1\"/></ItemSet></Items>";
    let out = eval_xml(&[skill], &[xbow], items, &mg("BoltShot", false), "", 95.0)?;
    let reload = out.number("ReloadTime").ok_or("no ReloadTime")?;
    assert!((reload - 0.8).abs() < 1e-6, "reload={reload}");
    Ok(())
}

#[test]
fn config_ailment_stacks_set_enemy_multipliers_and_conditions() -> Result<(), String> {
    let skill = sk(
        "AilAtk",
        Some(1.0),
        &["Spell", "Damage", "Physical", "Fire"],
        &["spell", "hit"],
        &[
            ("phys_min", 100.0),
            ("phys_max", 100.0),
            ("fire_min", 100.0),
            ("fire_max", 100.0),
            ("bleed_stack", 1.0),
            ("bleed_max", 4.0),
            ("bleed_ch", 100.0),
            ("poison_stack", 1.0),
            ("poison_max", 4.0),
            ("poison_ch", 100.0),
            ("ignite_stack", 1.0),
            ("ignite_max", 4.0),
        ],
    );
    let cfg = r#"<Input name="enemyIsBoss" string="None"/><Input name="enemyArmour" number="0"/><Input name="multiplierBleedsOnEnemy" number="3"/><Input name="multiplierPoisonOnEnemy" number="2"/><Input name="multiplierIgniteOnEnemy" number="1"/><Input name="customMods" string="100% increased Damage against Bleeding Enemies"/>"#;
    let out = run(&[skill], &mg("AilAtk", false), cfg)?;
    assert_eq!(out.number("BleedStackPotential"), Some(0.6));
    assert_eq!(out.number("PoisonStackPotential"), Some(0.4));
    assert_eq!(out.number("IgniteStackPotential"), Some(0.2));
    assert_eq!(out.number("AverageHit"), Some(200.0));
    Ok(())
}

#[test]
fn pinned_enemy_cannot_evade() -> Result<(), String> {
    let skill = || {
        sk(
            "Hit",
            Some(1.0),
            &["Attack", "Melee"],
            &["attack", "melee", "hit"],
            &[],
        )
    };
    let evasive = r#"<Input name="enemyEvasion" number="5000"/><Input name="customMods" string="100% less Accuracy Rating"/>"#;
    let free = run(&[skill()], &mg("Hit", false), evasive)?;
    assert_eq!(free.number("AccuracyHitChance"), Some(5.0));
    let pinned = format!(r#"{evasive}<Input name="conditionEnemyPinned" boolean="true"/>"#);
    let out = run(&[skill()], &mg("Hit", false), &pinned)?;
    assert_eq!(out.number("AccuracyHitChance"), Some(100.0));
    Ok(())
}

#[test]
fn crit_override_100_skips_accuracy_while_partial_override_scales() -> Result<(), String> {
    let s100 = sk(
        "Crit100",
        Some(1.0),
        &["Attack", "Melee"],
        &["attack", "melee", "hit"],
        &[("crit_ov_100", 1.0)],
    );
    let s50 = sk(
        "Crit50Lucky",
        Some(1.0),
        &["Attack", "Melee"],
        &["attack", "melee", "hit"],
        &[
            ("crit_ov_50", 1.0),
            ("crit_base_20", 1.0),
            ("crit_lucky", 1.0),
        ],
    );
    let cfg = r#"<Input name="enemyEvasion" number="5000"/><Input name="customMods" string="100% less Accuracy Rating"/>"#;
    let out100 = run(&[s100], &mg("Crit100", false), cfg)?;
    assert_eq!(out100.number("AccuracyHitChance"), Some(5.0));
    assert_eq!(out100.number("CritChance"), Some(100.0));

    let out50 = run(
        &[s50],
        &mg("Crit50Lucky", false),
        r#"<Input name="enemyEvasion" number="0"/>"#,
    )?;
    let cc = out50.number("CritChance").ok_or("no CritChance")?;
    assert!((cc - 36.0).abs() < 1e-6, "cc={cc}");
    Ok(())
}

#[test]
fn unarmed_and_non_weapon_attack_omit_weapon_flag() -> Result<(), String> {
    let unarmed_s = [sk(
        "UnarmedAtk",
        Some(1.0),
        &["Attack", "Melee"],
        &["attack", "melee", "hit"],
        &[],
    )];
    let non_weap_s = [sk(
        "NonWeapAtk",
        Some(1.0),
        &["Attack", "Melee"],
        &["nonWeaponAttack", "melee", "hit"],
        &[],
    )];
    let base_cfg =
        r#"<Input name="enemyIsBoss" string="None"/><Input name="enemyArmour" number="0"/>"#;
    let weap_cfg =
        format!(r#"{base_cfg}<Input name="customMods" string="100% increased Weapon Damage"/>"#);
    let u0 = run(&unarmed_s, &mg("UnarmedAtk", false), base_cfg)?;
    let u1 = run(&unarmed_s, &mg("UnarmedAtk", false), &weap_cfg)?;
    let n0 = run(&non_weap_s, &mg("NonWeapAtk", false), base_cfg)?;
    let n1 = run(&non_weap_s, &mg("NonWeapAtk", false), &weap_cfg)?;
    assert_eq!(u0.number("AverageHit"), u1.number("AverageHit"));
    assert_eq!(n0.number("AverageHit"), n1.number("AverageHit"));
    Ok(())
}

#[test]
fn dual_wield_stacking_bleed_ignite_and_chill_outputs() -> Result<(), String> {
    let sword = mk_weapon("DualSword", "One Hand Sword", 100, 100, 50, 100, None);
    let items = "<Items activeItemSet=\"1\"><Item id=\"1\">Rarity: Rare\nS1\nDualSword</Item><Item id=\"2\">Rarity: Rare\nS2\nDualSword</Item><ItemSet id=\"1\"><Slot name=\"Weapon 1\" itemId=\"1\"/><Slot name=\"Weapon 2\" itemId=\"2\"/></ItemSet></Items>";
    let skill = sk(
        "DualAil",
        None,
        &["Attack", "Melee"],
        &["attack", "melee", "hit"],
        &[
            ("bleed_stack", 1.0),
            ("bleed_ch", 100.0),
            ("ignite_stack", 1.0),
            ("chill_dur_50", 1.0),
        ],
    );
    let mut sm = Map::new();
    let tag = json!({ "type": "GlobalEffect", "effectType": "Debuff", "effectName": "ShockDur" });
    sm.insert("sd".to_owned(), json!({
        "mods": [{ "name": "SelfShockDuration", "mod_type": "INC", "value": 50.0, "flags": 0, "keyword_flags": 0, "tags": [tag] }],
        "groups": [], "div": null, "mult": null, "value": null, "base": null, "skill_flag": null
    }));
    let debuff = mk_skill_map(
        "ShockDurDebuff",
        Some(0.5),
        &["Spell"],
        &["spell"],
        &[("sd", 1.0)],
        &Value::Object(sm),
    );
    let gems = format!("{}{}", mg("DualAil", false), bg("ShockDurDebuff"));
    let cfg = r#"<Input name="enemyIsBoss" string="None"/><Input name="enemyArmour" number="0"/><Input name="enemyFireResist" number="0"/><Input name="enemyEvasion" number="0"/>"#;
    let out = eval_xml(&[skill, debuff], &[sword], items, &gems, cfg, 95.0)?;
    assert!(out.number("TotalBleedDPS").is_some());
    assert!(out.number("TotalIgniteDPS").is_some());
    assert_eq!(out.number("ChillDuration"), Some(12.0));
    assert_eq!(out.number("ChillEffectMod"), Some(1.0));
    assert_eq!(out.number("ShockDuration"), Some(12.0));
    Ok(())
}

#[test]
fn full_dps_dot_cap_and_cull_thresholds() -> Result<(), String> {
    let dot_skill = sk(
        "BigDot",
        Some(1.0),
        &["Spell", "Damage"],
        &["spell"],
        &[("fire_dot", 5000.0)],
    );
    let cull_skill = sk(
        "CritCullSkill",
        Some(1.0),
        &["Spell", "Damage", "Cold"],
        &["spell", "hit"],
        &[
            ("cold_min", 100.0),
            ("cold_max", 100.0),
            ("crit_cull_20", 1.0),
            ("crit_ov_50", 1.0),
        ],
    );
    let cfg = r#"<Input name="enemyIsBoss" string="None"/><Input name="enemyFireResist" number="0"/><Input name="enemyColdResist" number="0"/>"#;
    assert_eq!(
        run(&[dot_skill], &mg("BigDot", true), cfg)?.number("FullDotDPS"),
        Some(1000.0)
    );

    let cull_out = run(&[cull_skill], &mg("CritCullSkill", false), cfg)?;
    let comb = cull_out.number("CombinedDPS").ok_or("no CombinedDPS")?;
    let avg = cull_out.number("AverageDamage").ok_or("no AverageDamage")?;
    assert!((comb - avg / 0.9).abs() < 1e-6, "comb={comb} avg={avg}");
    Ok(())
}

#[test]
fn evasion_flags_blind_speed_guard_ci_full_life_and_recharge() -> Result<(), String> {
    assert_eq!(
        run(&[fb("AlwaysEv", &["AlwaysEvade"])], &bg("AlwaysEv"), "")?.number("MeleeEvadeChance"),
        Some(100.0)
    );
    let no_ev_cfg = r#"<Input name="customMods" string="+10000 to Evasion Rating"/>"#;
    assert_eq!(
        run(
            &[fb("CannotEv", &["CannotEvade"])],
            &bg("CannotEv"),
            no_ev_cfg
        )?
        .number("MeleeEvadeChance"),
        Some(0.0)
    );

    let eva_cfg = r#"<Input name="customMods" string="+500 to Evasion Rating"/>"#;
    let blind_cfg = r#"<Input name="conditionEnemyBlinded" boolean="true"/><Input name="customMods" string="+500 to Evasion Rating"/>"#;
    let unblinded = run(&[], "", eva_cfg)?;
    let blinded = run(&[], "", blind_cfg)?;
    assert!(blinded.number("MeleeEvadeChance") > unblinded.number("MeleeEvadeChance"));

    let fire100 = |id| {
        sk(
            id,
            Some(1.0),
            &["Spell", "Damage", "Fire"],
            &["spell", "hit"],
            &[("fire_min", 100.0), ("fire_max", 100.0)],
        )
    };
    let ci_gems = format!("{}{}", mg("FullLifeSpell", false), bg("LifeReach"));
    let ci_cfg = r#"<Input name="enemyIsBoss" string="None"/><Input name="enemyFireResist" number="0"/><Input name="customMods" string="Maximum Life becomes 1, immune to Chaos damage&#10;100% increased Damage while on Full Life"/>"#;
    let ci_skills = [
        fire100("FullLifeSpell"),
        fb(
            "LifeReach",
            &[
                "EnergyShieldRechargeAppliesToLife",
                "NoEnergyShieldRecharge",
            ],
        ),
    ];
    let ci_recharge = run(&ci_skills, &ci_gems, ci_cfg)?;
    assert_eq!(ci_recharge.number("AverageHit"), Some(200.0));
    assert!(ci_recharge.number("LifeRecharge").is_some());
    assert_eq!(ci_recharge.number("EnergyShieldRecharge"), None);

    let zero_spd = run(
        &[fire100("ZeroSpd")],
        &mg("ZeroSpd", false),
        r#"<Input name="customMods" string="100% less Cast Speed"/>"#,
    )?;
    assert_eq!(zero_spd.number("Speed"), Some(0.0));
    Ok(())
}
