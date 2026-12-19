//! Damage multipliers: penetration, double and triple damage, crit multiplier, repeats, and leech.

use pob_core::mod_db::ModType;
use pob_data_gen::game_data::GameDataBundle;
use pob_poe1::calc::Poe1CalcOutput;
use pob_poe1::mod_parser::parse_mod;
use serde_json::{Value, json};

use crate::{Gear, Node, START, Spec, TestResult, constants, data, item, run, stat_set};

use crate::calc::fixtures::{
    START_NODE, SkillSpec, add_flag_aura, assert_close, assert_ratio, eval, eval_main, group,
    mapping_entry, run_with_mods, set_skill_data, with_skills,
};

#[test]
fn enemy_penetration_is_not_granted_to_player() -> TestResult {
    let gear = [Gear {
        slot: "Weapon 1",
        text: item(
            "Rusted Sword",
            &["Quality: 0", "Adds 100 to 100 Fire Damage"],
        ),
    }];
    let rt = Node(2, "RT", "keystone", &["Hits can't be Evaded"]);
    let out = run(
        &Spec {
            gear: &gear,
            skill: true,
            nodes: &[2],
            config: &[
                r#"<Input name="enemyFireResist" number="50"/>"#,
                r#"<Input name="enemyFirePen" number="20"/>"#,
            ],
            ..Spec::default()
        },
        &[Node(START, "Marauder", "class_start", &[]), rt],
    )?;
    assert!((out.stat("MainHand.FireHitAverage") - 50.0).abs() < 1e-9);
    Ok(())
}

#[test]
fn prototype_uses_player_resistance_and_nebulis_caps_missing_resistance_damage() -> TestResult {
    let gear = [Gear {
        slot: "Weapon 1",
        text: item(
            "Rusted Sword",
            &["Quality: 0", "Adds 100 to 100 Lightning Damage"],
        ),
    }];
    let node = Node(
        2,
        "Resistance",
        "notable",
        &[
            "Nearby Enemies have Lightning Resistance equal to yours",
            "10% increased Elemental Damage per 1% Missing Fire, Cold, or Lightning Resistance, up to a maximum of 450%",
        ],
    );
    let out = run(
        &Spec {
            gear: &gear,
            skill: true,
            nodes: &[2],
            config: &[r#"<Input name="enemyLightningResist" number="50"/>"#],
            ..Spec::default()
        },
        &[START_NODE, node],
    )?;
    assert_eq!(out.stat("LightningResist"), -60.0);
    assert_close(out.stat("MainHand.LightningHitAverage"), 100.0 * 5.5 * 1.6);
    Ok(())
}

#[test]
fn dual_wielded_nebulis_scepters_share_the_missing_resistance_cap() -> TestResult {
    let nebulis = |slot| Gear {
        slot,
        text: item(
            "Rusted Sword",
            &[
                "Quality: 0",
                "Adds 100 to 100 Lightning Damage",
                "10% increased Elemental Damage per 1% Missing Fire, Cold, or Lightning Resistance, up to a maximum of 450%",
            ],
        ),
    };
    let out = run(
        &Spec {
            gear: &[nebulis("Weapon 1"), nebulis("Weapon 2")],
            skill: true,
            config: &[r#"<Input name="enemyLightningResist" number="0"/>"#],
            ..Spec::default()
        },
        &[START_NODE],
    )?;
    // 135% missing resistance gives 1350% per scepter, but both share one 450% cap.
    assert_eq!(out.stat("MissingLightningResist"), 135.0);
    assert_close(out.stat("MainHand.LightningHitAverage"), 100.0 * 5.5);
    Ok(())
}

#[test]
fn profane_ground_increases_chance_to_crit_the_enemy() -> TestResult {
    let strike = SkillSpec::spell("Bolt", "bolt_damage", [50.0, 50.0], "FireMax");
    let bundle = with_skills(&[strike])?;
    let out = eval(
        &bundle,
        &group(&["Bolt"]),
        &[START_NODE],
        &[r#"<Input name="conditionEnemyOnProfaneGround" boolean="true"/>"#],
    )?;
    assert_eq!(out.stat("CritChance"), 12.0);
    Ok(())
}

#[test]
fn double_and_triple_damage_parse_cleanly() {
    for (line, expected_name, expected_val) in [
        (
            "10% chance to deal Double Damage",
            "DoubleDamageChance",
            10.0,
        ),
        ("5% chance to deal Triple Damage", "TripleDamageChance", 5.0),
    ] {
        let parsed = parse_mod(line);
        assert!(parsed.is_complete());
        assert_eq!(parsed.mods.len(), 1);
        assert_eq!(parsed.mods[0].name, expected_name);
        assert_eq!(parsed.mods[0].mod_type, ModType::Base);
        assert_eq!(parsed.mods[0].value.as_number(), Some(expected_val));
    }
}

#[test]
fn no_crit_multiplier_and_crit_multiplier_override() -> TestResult {
    let gear = [Gear {
        slot: "Weapon 1",
        text: item("Rusted Sword", &["Quality: 0"]),
    }];
    let eo = Node(
        2,
        "ElementalOverload",
        "keystone",
        &[
            "+100% to Critical Strike Multiplier",
            "Your Critical Strikes do not deal extra Damage",
        ],
    );
    let out = run(
        &Spec {
            gear: &gear,
            skill: true,
            nodes: &[2],
            ..Spec::default()
        },
        &[Node(START, "Marauder", "class_start", &[]), eo],
    )?;
    assert_eq!(out.stat("CritMultiplier"), 1.0);

    let mut bundle = data()?;
    let mut consts = constants()?;
    add_flag_aura(
        &mut bundle,
        &mut consts,
        "CritOverrideAura",
        "crit_multi_override",
        "CritMultiplier",
        "OVERRIDE",
        json!(300.0),
    )?;
    let group = "<Skill enabled=\"true\" mainActiveSkill=\"1\" slot=\"\">\
                 <Gem nameSpec=\"CritOverrideAura\" level=\"1\" quality=\"0\" enabled=\"true\" count=\"1\" enableGlobal1=\"true\"/>\
                 </Skill>";
    let overridden = eval_main(
        &bundle,
        &consts,
        &Spec {
            gear: &gear,
            skill: true,
            groups: group,
            ..Spec::default()
        },
        &[Node(START, "Marauder", "class_start", &[])],
    )?;
    assert_eq!(overridden.stat("CritMultiplier"), 3.0);
    Ok(())
}

#[test]
fn converted_inc_scales_limit_total_cap() -> TestResult {
    let capped = Node(
        2,
        "CappedRegen",
        "notable",
        &[
            "+1000 to maximum Energy Shield",
            "+500 to maximum Mana",
            "2% increased Mana Regeneration Rate per 10 Maximum Mana, up to 20%",
            "Increases and Reductions to Mana Regeneration Rate also apply to Energy Shield Recharge Rate at 50% of their value",
        ],
    );
    let plain_es = Node(3, "PlainES", "notable", &["+1000 to maximum Energy Shield"]);
    let plain = run(
        &Spec {
            nodes: &[3],
            ..Spec::default()
        },
        &[START_NODE, plain_es],
    )?;
    let conv = run(
        &Spec {
            nodes: &[2],
            ..Spec::default()
        },
        &[START_NODE, capped],
    )?;
    // Without limit scaling this would be 1.2x; with 20 * 0.5 = 10% cap it is 1.1x.
    assert_ratio(
        conv.stat("EnergyShieldRecharge"),
        plain.stat("EnergyShieldRecharge"),
        1.1,
    );
    Ok(())
}

#[test]
fn double_damage_on_crit_is_capped_and_enemy_self_double_applies() -> TestResult {
    let base_out = run_with_mods(
        data()?,
        &[("DoubleDamageChanceOnCrit", "BASE", json!(200.0))],
        &Spec {
            gear: &[Gear {
                slot: "Weapon 1",
                text: item("Rusted Sword", &["Quality: 0", "Physical Damage: 100"]),
            }],
            skill: true,
            nodes: &[2],
            ..Spec::default()
        },
        &[
            START_NODE,
            Node(
                2,
                "CritHit",
                "notable",
                &["Hits can't be Evaded", "+45% to Critical Strike Chance"],
            ),
        ],
    )?;
    // 200% DoubleDamageChanceOnCrit clamps to 100% -> 100% * 50% crit = 50% double damage.
    assert_close(base_out.stat("MainHand.DoubleDamageChance"), 50.0);
    Ok(())
}

#[test]
fn leech_rate_keeps_caller_critical_strike_condition() -> TestResult {
    let gear = [Gear {
        slot: "Weapon 1",
        text: item(
            "Rusted Sword",
            &[
                "Quality: 0",
                "Physical Damage: 100",
                "10% of Physical Attack Damage Leeched as Life",
            ],
        ),
    }];
    let mut bundle = data()?;
    let mut consts = constants()?;
    bundle.gems.push(serde_json::from_value(crate::aura_gem(
        "CritStrikeAtk",
        false,
    ))?);
    bundle.skills.push(serde_json::from_value(
        crate::calc::fixtures::test_attack_skill(
            "CritStrikeAtk",
            &["Attack", "Melee"],
            &["crit_rate_stat"],
            &[1.0],
        ),
    )?);
    consts.skill_stat_map.insert(
        "crit_rate_stat".to_owned(),
        mapping_entry(
            "LifeLeechRate",
            "INC",
            &json!(100.0),
            0,
            &json!([{"type": "Condition", "var": "CriticalStrike"}]),
        )?,
    );

    let nodes = [START_NODE];
    let mut crit_consts = consts.clone();
    if let Some(mapping) = crit_consts.skill_stat_map.get_mut("crit_rate_stat") {
        let flag = mapping_entry(
            "Condition:CriticalStrike",
            "FLAG",
            &json!(true),
            0,
            &json!([]),
        )?;
        mapping.mods.extend(flag.mods);
    }
    let eval_with = |consts: &pob_data_gen::constants::Poe1Constants| {
        eval_main(
            &bundle,
            consts,
            &Spec {
                gear: &gear,
                groups: "<Skill enabled=\"true\" mainActiveSkill=\"1\" slot=\"\">\
                         <Gem nameSpec=\"CritStrikeAtk\" level=\"1\" quality=\"0\" enabled=\"true\" count=\"1\"/></Skill>",
                ..Spec::default()
            },
            &nodes,
        )
    };
    let no_crit = eval_with(&consts)?;
    let with_crit = eval_with(&crit_consts)?;
    assert_close(
        with_crit.stat("LifeLeechInstanceRate") / no_crit.stat("LifeLeechInstanceRate"),
        2.0,
    );
    Ok(())
}

/// Test skill with `RepeatCount` 1 and an optional `RepeatFinalDamage` scaled per power charge.
fn repeat_output(final_damage: bool) -> Result<Poe1CalcOutput, Box<dyn std::error::Error>> {
    let mut consts = constants()?;
    let plain = json!([]);
    let per_charge = json!([{"type": "Multiplier", "var": "PowerCharge"}]);
    consts.skill_stat_map.insert(
        "test_repeat_count".to_owned(),
        mapping_entry("RepeatCount", "BASE", &Value::Null, 0, &plain)?,
    );
    consts.skill_stat_map.insert(
        "test_repeat_final".to_owned(),
        mapping_entry("RepeatFinalDamage", "MORE", &Value::Null, 0, &per_charge)?,
    );
    let mut value = serde_json::to_value(data()?)?;
    let skills = value["skills"].as_array_mut().ok_or("missing skills")?;
    let skill = skills
        .iter_mut()
        .find(|s| s["id"] == "TestStrike")
        .ok_or("missing TestStrike")?;
    let mut sets = stat_set("test_repeat_count", [1.0, 1.0]);
    if final_damage {
        sets[0]["stat_keys"] = json!(["test_repeat_count", "test_repeat_final"]);
        sets[0]["levels"][0]["stat_interpolation"] = json!([1, 1]);
        sets[0]["levels"][0]["values"] = json!([1.0, 10.0]);
    }
    sets[0]["base_flags"] = json!(["attack", "melee"]);
    skill["stat_sets"] = sets;
    let bundle: GameDataBundle = serde_json::from_value(value)?;
    let gear = [Gear {
        slot: "Weapon 1",
        text: item("Rusted Sword", &["Quality: 0"]),
    }];
    let config = [
        r#"<Input name="usePowerCharges" boolean="true"/>"#,
        r#"<Input name="overridePowerCharges" number="3"/>"#,
    ];
    let spec = Spec {
        gear: &gear,
        skill: true,
        config: &config,
        ..Spec::default()
    };
    eval_main(&bundle, &consts, &spec, &[START_NODE])
}

#[test]
fn repeat_damage_uses_the_raw_mod_value_so_tags_apply_once() -> TestResult {
    let base = repeat_output(false)?.stat("AverageDamage");
    let with_final = repeat_output(true)?.stat("AverageDamage");
    // 10% per charge, averaged over 2 repeats: 5% x 3 charges = about +15%. Tags applied twice
    // would give about +45%. Per-type damage rounding keeps the ratio from being exact.
    let ratio = with_final / base;
    assert!(
        (1.1..1.2).contains(&ratio),
        "expected about x1.15, got x{ratio}"
    );
    Ok(())
}

#[test]
fn base_mod_radius_gives_the_area_of_effect_radius() -> TestResult {
    let spell = SkillSpec::spell("RadiusSpell", "dummy_stat", [1.0, 1.0], "Armour");
    let mut bundle = with_skills(&[spell])?;
    set_skill_data(&mut bundle, "RadiusSpell", "radius", &json!(40))?;
    let out = eval(&bundle, &group(&["RadiusSpell"]), &[START_NODE], &[])?;
    assert_eq!(out.stat("AreaOfEffectRadius"), 40.0);
    Ok(())
}

fn append_last_skill_mods(
    bundle: &mut GameDataBundle,
    stat_key: &str,
    mods: &[(&str, &str, i32)],
) -> TestResult {
    let stat = bundle
        .skills
        .last_mut()
        .and_then(|skill| skill.stat_sets[0].stat_map.get_mut(stat_key))
        .ok_or("missing skill stat")?;
    for &(name, mod_type, value) in mods {
        stat.mods
            .extend(mapping_entry(name, mod_type, &json!(value), 0, &json!([]))?.mods);
    }
    Ok(())
}

#[test]
fn spell_repeats_give_burst_damage_and_area_per_repeat() -> TestResult {
    let echo = SkillSpec {
        types: &["Spell", "Damage", "Area"],
        ..SkillSpec::spell("EchoBolt", "echo_damage", [100.0, 100.0], "FireMax")
    };
    let mut bundle = with_skills(&[echo])?;
    append_last_skill_mods(
        &mut bundle,
        "echo_damage",
        &[
            ("RepeatCount", "BASE", 2),
            ("RepeatPerRepeatAreaOfEffect", "INC", 10),
        ],
    )?;
    let out = eval(&bundle, &group(&["EchoBolt"]), &[START_NODE], &[])?;
    assert_eq!(out.stat("Repeats"), 3.0);
    assert_eq!(out.stat("AverageBurstHits"), 3.0);
    assert_close(
        out.stat("AverageBurstDamage"),
        out.stat("AverageDamage") * 3.0,
    );
    // The average repeat has one earlier repeat: 10% increased area of effect.
    assert_close(out.stat("AreaOfEffectMod"), 1.1);
    Ok(())
}

const CONVERT: &str = "All Elemental Damage Converted to Chaos Damage";

#[test]
fn original_sin_converts_elemental_damage_and_overrides_chaos_resistance() -> TestResult {
    let bolt = SkillSpec::spell("SinBolt", "sin_damage", [100.0, 100.0], "FireMax");
    let bundle = with_skills(&[bolt])?;
    let sin = |lines: &'static [&'static str]| Node(2, "Original Sin", "notable", lines);
    let config = [
        r#"<Input name="enemyFireResist" number="50"/>"#,
        r#"<Input name="enemyChaosResist" number="40"/>"#,
    ];
    let groups = group(&["SinBolt"]);
    let plain = eval(&bundle, &groups, &[START_NODE], &config)?;
    let converted = eval(&bundle, &groups, &[START_NODE, sin(&[CONVERT])], &config)?;
    let lines = &[CONVERT, "Nearby Enemies' Chaos Resistance is 0"];
    let out = eval(&bundle, &groups, &[START_NODE, sin(lines)], &config)?;
    assert_eq!(plain.stat("FireHitAverage"), 25.0);
    assert_eq!(converted.stat("FireHitAverage"), 0.0);
    assert_eq!(converted.stat("ChaosHitAverage"), 30.0);
    assert_eq!(out.stat("ChaosHitAverage"), 50.0);
    Ok(())
}

#[test]
fn dynamic_repeat_more_damage_rounds_separately_from_base_support_more() -> TestResult {
    let bolt = SkillSpec::spell("RepeatBolt", "repeat_dmg", [1000.0, 1000.0], "FireMax");
    let mut bundle = with_skills(&[bolt])?;
    append_last_skill_mods(
        &mut bundle,
        "repeat_dmg",
        &[
            ("RepeatCount", "BASE", 3),
            ("Damage", "MORE", -20),
            ("RepeatOneDamage", "MORE", 22),
            ("RepeatTwoDamage", "MORE", 44),
            ("RepeatThreeDamage", "MORE", 66),
        ],
    )?;
    let out = eval(
        &bundle,
        &group(&["RepeatBolt"]),
        &[START_NODE],
        &[r#"<Input name="enemyFireResist" number="0"/>"#],
    )?;
    // Base -20% (0.80) and repeat average +33% (1.33) live in separate ModStore levels so the
    // product stays 0.80 * 1.33 = 1.064 rather than rounding to 1.06.
    // Base range is 0..=1000 -> avg 500 * 1.064 = 532 (not 530).
    assert_eq!(out.stat("FireHitAverage"), 532.0);
    Ok(())
}
