//! Poison, chaos, and ignite damage-over-time interactions with enemy modifiers.

use serde_json::json;

use crate::calc::fixtures::{
    START_NODE, SkillSpec, add_flag_aura, add_skill, assert_close, eval_main,
};
use crate::{Gear, Node, START, Spec, TestResult, constants, data, item};

/// Ignite and Chill durations under a curse whose single stat sets `mod_name`.
fn cursed_ailment_durations(
    stat: &str,
    mod_name: &str,
    mod_type: &str,
    value: f64,
) -> Result<(f64, f64), Box<dyn std::error::Error>> {
    let mut bundle = data()?;
    let consts = constants()?;
    let mut curse = SkillSpec::spell("TestCurse", stat, [value; 2], mod_name);
    curse.types = &["Spell", "Hex", "AppliesCurse"];
    curse.mod_type = mod_type;
    curse.tags = json!([{"type": "GlobalEffect", "effectType": "Curse"}]);
    add_skill(&mut bundle, &curse)?;
    let gear = [Gear {
        slot: "Weapon 1",
        text: item(
            "Rusted Sword",
            &["Adds 100 to 100 Fire Damage", "Adds 100 to 100 Cold Damage"],
        ),
    }];
    let node = Node(
        2,
        "Ailment Duration",
        "notable",
        &[
            "Your Hits always Ignite",
            "17% increased Duration of Ailments on Enemies",
        ],
    );
    let out = eval_main(
        &bundle,
        &consts,
        &Spec {
            gear: &gear,
            skill: true,
            nodes: &[2],
            groups: r#"<Skill enabled="true"><Gem nameSpec="TestCurse" level="1" enabled="true" enableGlobal1="true"/></Skill>"#,
            ..Spec::default()
        },
        &[START_NODE, node],
    )?;
    Ok((out.stat("IgniteDuration"), out.stat("ChillDuration")))
}

#[test]
fn curse_modifiers_extend_ignite_and_are_additive_for_chill() -> TestResult {
    let (ignite, chill) = cursed_ailment_durations(
        "enemy_ailment_duration",
        "SelfElementalAilmentDuration",
        "INC",
        20.0,
    )?;
    assert_close(ignite, 4.0 * 1.17 * 1.2);
    assert_close(chill, 2.0 * 1.37);
    Ok(())
}

#[test]
fn slower_debuff_expiration_extends_ignite_and_chill() -> TestResult {
    // Temporal Chains makes debuffs on the enemy expire 40% slower.
    let (ignite, chill) =
        cursed_ailment_durations("buff_time_passed_-%", "BuffExpireFaster", "MORE", -40.0)?;
    assert_close(ignite, 4.0 * 1.17 / 0.6);
    assert_close(chill, 2.0 * 1.17 / 0.6);
    Ok(())
}

#[test]
fn cruelty_scales_ailment_source_damage_without_scaling_the_hit() -> TestResult {
    let mut bundle = data()?;
    add_skill(
        &mut bundle,
        &SkillSpec::spell(
            "IgniteSpell",
            "spell_minimum_base_fire_damage",
            [100.0; 2],
            "FireMin",
        ),
    )?;
    let mut cruelty = SkillSpec::support(
        "Cruelty",
        &["Spell"],
        "has_cruelty",
        [1.0; 2],
        "Damage",
        "MORE",
    );
    cruelty.tags = json!([{"type": "Multiplier", "var": "Cruelty"}]);
    add_skill(&mut bundle, &cruelty)?;
    let support = bundle.skills.last_mut().ok_or("missing support")?;
    support.stat_sets[0]
        .stat_map
        .get_mut("has_cruelty")
        .ok_or("missing damage")?
        .mods[0]
        .flags = 8;
    support.base_mods = serde_json::from_value(json!([{
        "name": "Cruelty", "mod_type": "FLAG", "value": true, "flags": 0, "keyword_flags": 0,
        "tags": [{"type": "SkillType", "neg": true, "skillTypeList": ["SummonsTotem", "Trapped", "RemoteMined"]}]
    }]))?;
    let ignite = Node(2, "Ignite", "notable", &["Your Hits always Ignite"]);
    let nodes = [START_NODE, ignite];
    let consts = constants()?;
    let run = |cfg: &[&str]| {
        eval_main(
            &bundle,
            &consts,
            &Spec {
                nodes: &[2],
                config: cfg,
                groups: r#"<Skill enabled="true" mainActiveSkill="1">
                <Gem nameSpec="IgniteSpell" level="1" enabled="true" enableGlobal1="true"/>
                <Gem nameSpec="Cruelty" level="1" enabled="true" enableGlobal1="true"/>
            </Skill>"#,
                ..Spec::default()
            },
            &nodes,
        )
    };
    let base = run(&[r#"<Input name="overrideCruelty" number="0"/>"#])?;
    let cruel = run(&[])?;
    assert_close(cruel.stat("AverageHit"), base.stat("AverageHit"));
    assert_close(
        cruel.stat("IgniteFireMin"),
        base.stat("IgniteFireMin") * 1.4,
    );
    assert_close(cruel.stat("IgniteDPS"), base.stat("IgniteDPS") * 1.4);
    Ok(())
}

#[test]
fn chaos_poison_chance_zero_chaos_and_dot_cap() -> TestResult {
    let mut bundle = data()?;
    let mut consts = constants()?;
    add_flag_aura(
        &mut bundle,
        &mut consts,
        "ChaosPoisonAura",
        "chaos_poison",
        "ChaosPoisonChance",
        "BASE",
        json!(50.0),
    )?;
    let gear = [Gear {
        slot: "Weapon 1",
        text: item(
            "Rusted Sword",
            &["Quality: 0", "Adds 90 to 80 Physical Damage"],
        ),
    }];
    let node = Node(
        2,
        "PoisonNode",
        "notable",
        &[
            "Hits can't be Evaded",
            "Never deal Critical Strikes",
            "50% chance to Poison on Hit",
        ],
    );
    let group = "<Skill enabled=\"true\" mainActiveSkill=\"1\" slot=\"\">\
                 <Gem nameSpec=\"ChaosPoisonAura\" level=\"1\" quality=\"0\" enabled=\"true\" count=\"1\" enableGlobal1=\"true\"/>\
                 </Skill>";
    let out = eval_main(
        &bundle,
        &consts,
        &Spec {
            gear: &gear,
            skill: true,
            nodes: &[2],
            groups: group,
            config: &[r#"<Input name="enemyChaosResist" number="0"/>"#],
            ..Spec::default()
        },
        &[Node(START, "Marauder", "class_start", &[]), node],
    )?;
    // 0 Chaos hit damage => ChaosPoisonChance does not inflate PoisonChance or dilute PoisonDPS.
    assert_eq!(out.stat("PoisonChance"), 50.0);
    assert!((out.stat("PoisonDPS") - 30.0).abs() < 1e-6);

    // 3.22: TotalDotDPS and FullDPS DoT totals cap at 35_791_394.0.
    let big_gear = [Gear {
        slot: "Weapon 1",
        text: item(
            "Rusted Sword",
            &[
                "Quality: 0",
                "Adds 20000000 to 20000000 Physical Damage",
                "Adds 20000000 to 20000000 Fire Damage",
            ],
        ),
    }];
    let big_node = Node(
        3,
        "BigDots",
        "notable",
        &[
            "Hits can't be Evaded",
            "Never deal Critical Strikes",
            "Your Hits always Ignite",
            "100% chance to cause Bleeding on Hit",
            "100% chance to Poison on Hit",
        ],
    );
    let capped = eval_main(
        &bundle,
        &consts,
        &Spec {
            gear: &big_gear,
            skill: true,
            nodes: &[3],
            config: &[
                r#"<Input name="enemyFireResist" number="0"/>"#,
                r#"<Input name="enemyChaosResist" number="0"/>"#,
                r#"<Input name="enemyArmour" number="0"/>"#,
            ],
            ..Spec::default()
        },
        &[Node(START, "Marauder", "class_start", &[]), big_node],
    )?;
    assert_eq!(capped.stat("TotalDotDPS"), 35_791_394.0);
    Ok(())
}

#[test]
fn dot_damage_uses_enemy_damage_taken_modifiers() -> TestResult {
    let gear = [Gear {
        slot: "Weapon 1",
        text: item(
            "Rusted Sword",
            &["Quality: 0", "Adds 100 to 100 Fire Damage"],
        ),
    }];
    let nodes = [
        START_NODE,
        Node(
            2,
            "Ignite",
            "notable",
            &[
                "Hits can't be Evaded",
                "Your Hits always Ignite",
                "Never deal Critical Strikes",
            ],
        ),
    ];
    let dps = |config: &[&str]| -> Result<f64, Box<dyn std::error::Error>> {
        let spec = Spec {
            gear: &gear,
            skill: true,
            nodes: &[2],
            config,
            ..Spec::default()
        };
        Ok(eval_main(&data()?, &constants()?, &spec, &nodes)?.stat("IgniteDPS"))
    };
    let resist = r#"<Input name="enemyFireResist" number="0"/>"#;
    let shocked = [
        resist,
        r#"<Input name="conditionEnemyShocked" boolean="true"/>"#,
        r#"<Input name="conditionShockEffect" number="50"/>"#,
    ];
    let plain = dps(&[resist])?;
    assert!(plain > 0.0);
    assert!((dps(&shocked)? / plain - 1.5).abs() < 1e-6);
    Ok(())
}

#[test]
fn ignite_dot_multi_weights_hit_and_crit_ignite_chances() -> TestResult {
    let mut bundle = data()?;
    let consts = constants()?;
    add_skill(
        &mut bundle,
        &SkillSpec::spell(
            "FirePulse",
            "spell_minimum_base_fire_damage",
            [100.0, 100.0],
            "FireMin",
        ),
    )?;
    let skill = bundle
        .skills
        .iter_mut()
        .find(|s| s.id == "FirePulse")
        .ok_or("missing FirePulse")?;
    skill.stat_sets[0]
        .base_mods
        .push(serde_json::from_value(json!({
            "name": "FireMax",
            "mod_type": "BASE",
            "value": 100.0,
            "flags": 0,
            "keyword_flags": 0,
            "tags": []
        }))?);
    let group = "<Skill enabled=\"true\" mainActiveSkill=\"1\" slot=\"\">\
                 <Gem nameSpec=\"FirePulse\" level=\"1\" quality=\"0\" enabled=\"true\" count=\"1\"/>\
                 </Skill>";
    let resist = r#"<Input name="enemyFireResist" number="0"/>"#;

    // With 0% ignite on hit and 100% ignite on crit, every ignite comes from a crit, so
    // `IgniteDotMulti` equals `CritIgniteDotMulti` (1.5).
    let crit_only = eval_main(
        &bundle,
        &consts,
        &Spec {
            groups: group,
            config: &[resist],
            ..Spec::default()
        },
        &[START_NODE],
    )?;
    assert!((crit_only.stat("CritIgniteDotMulti") - 1.5).abs() < 1e-6);
    assert!((crit_only.stat("IgniteDotMulti") - 1.5).abs() < 1e-6);

    // With 50% ignite on hit and <100% crit chance, `IgniteDotMulti` sits between 1.0 and 1.5.
    let node = Node(2, "IgniteChance", "notable", &["50% chance to Ignite"]);
    let mixed = eval_main(
        &bundle,
        &consts,
        &Spec {
            nodes: &[2],
            groups: group,
            config: &[resist],
            ..Spec::default()
        },
        &[START_NODE, node],
    )?;
    let multi = mixed.stat("IgniteDotMulti");
    assert!(
        multi > 1.0 && multi < 1.5,
        "expected weighted multi in (1.0, 1.5), got {multi}"
    );

    // Without ignite base damage (`base_dps == 0`), `IgniteDotMulti` stays at non-crit `hit_multi`.
    add_skill(
        &mut bundle,
        &SkillSpec::spell(
            "ColdPulse",
            "spell_minimum_base_cold_damage",
            [100.0, 100.0],
            "ColdMin",
        ),
    )?;
    let cold_group = "<Skill enabled=\"true\" mainActiveSkill=\"1\" slot=\"\">\
                      <Gem nameSpec=\"ColdPulse\" level=\"1\" quality=\"0\" enabled=\"true\" count=\"1\"/>\
                      </Skill>";
    let no_ignite_dmg = eval_main(
        &bundle,
        &consts,
        &Spec {
            groups: cold_group,
            config: &[resist],
            ..Spec::default()
        },
        &[START_NODE],
    )?;
    assert!((no_ignite_dmg.stat("CritIgniteDotMulti") - 1.5).abs() < 1e-6);
    assert!((no_ignite_dmg.stat("IgniteDotMulti") - 1.0).abs() < 1e-6);
    Ok(())
}
