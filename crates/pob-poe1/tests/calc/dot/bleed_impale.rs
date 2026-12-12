//! Bleed and impale damage: enemy physical reduction, movement, and crush.

use std::fmt::Write;

use pob_core::mod_db::ModFlags;
use serde_json::json;

use crate::calc::fixtures::{START_NODE, SkillSpec, add_skill, eval_main};
use crate::{Gear, Node, START, Spec, TestResult, constants, data, item, run};

fn bleed_sword() -> [Gear; 1] {
    [Gear {
        slot: "Weapon 1",
        text: item(
            "Rusted Sword",
            &["Quality: 0", "Adds 90 to 80 Physical Damage"],
        ),
    }]
}

#[test]
fn bleed_moving_and_enemy_physical_reduction() -> TestResult {
    let gear = bleed_sword();
    let mk_nodes = || {
        [
            Node(START, "Marauder", "class_start", &[]),
            Node(
                2,
                "Bleed",
                "notable",
                &[
                    "Hits can't be Evaded",
                    "Never deal Critical Strikes",
                    "100% chance to cause Bleeding on Hit",
                    "100% chance to Impale Enemies on Hit",
                ],
            ),
        ]
    };
    let moving_out = run(
        &Spec {
            gear: &gear,
            skill: true,
            nodes: &[2],
            config: &[
                r#"<Input name="conditionEnemyMoving" boolean="true"/>"#,
                r#"<Input name="enemyArmour" number="0"/>"#,
            ],
            ..Spec::default()
        },
        &mk_nodes(),
    )?;
    // 70.0 * 3.0 (moving +200% MORE) = 210.0.
    assert!((moving_out.stat("BleedDPS") - 210.0).abs() < 1e-6);
    let stacks = moving_out.stat("Speed") * moving_out.stat("BleedDuration");
    assert!((moving_out.stat("BleedStacks") - stacks).abs() < 1e-9);
    assert!((moving_out.stat("BleedStackPotential") - stacks).abs() < 1e-9);
    assert!((moving_out.stat("BleedRollAverage") - stacks / (stacks + 1.0) * 100.0).abs() < 1e-9);
    // The weapon has the source damage of its bleeding, which the bleeding deals 70% of per
    // second: 210 / 0.7 = 300 (`calcAilmentSourceDamage`).
    for source in ["BleedPhysicalMin", "BleedPhysicalMax"] {
        let weapon = moving_out.stat(&format!("MainHand.{source}"));
        assert!((weapon - 300.0).abs() < 1e-6, "{source}: {weapon}");
        assert!(!moving_out.stats.contains_key(source), "{source}");
    }
    assert!((moving_out.stat("MainHand.BleedDotMulti") - 1.0).abs() < 1e-9);

    let pdr_out = run(
        &Spec {
            gear: &gear,
            skill: true,
            nodes: &[2],
            config: &[
                r#"<Input name="conditionEnemyMoving" boolean="true"/>"#,
                r#"<Input name="enemyPhysicalReduction" number="20"/>"#,
                r#"<Input name="enemyArmour" number="0"/>"#,
            ],
            ..Spec::default()
        },
        &mk_nodes(),
    )?;
    // 20% enemy PDR reduces Hit, Bleed, and Impale by 20%.
    assert!((pdr_out.stat("MainHand.PhysicalHitAverage") - 106.0 * 0.8).abs() < 1e-6);
    assert!((pdr_out.stat("BleedDPS") - 210.0 * 0.8).abs() < 1e-6);
    assert!((pdr_out.stat("ImpaleDPS") - (106.0 * 0.5 * 1.5 * 0.8)).abs() < 1e-6);
    Ok(())
}

#[test]
fn bleed_stack_potential_override_keeps_bleed_stacks_and_emits_when_zero_dps() -> TestResult {
    let sword = bleed_sword();
    let eval_bleed = |stats: &'static [&'static str], config: &[&str]| {
        let nodes = [
            Node(START, "Marauder", "class_start", &[]),
            Node(2, "Bleed", "notable", stats),
        ];
        run(
            &Spec {
                gear: &sword,
                skill: true,
                nodes: &[2],
                config,
                ..Spec::default()
            },
            &nodes,
        )
    };
    let overridden = eval_bleed(
        &[
            "Hits can't be Evaded",
            "Never deal Critical Strikes",
            "100% chance to cause Bleeding on Hit",
        ],
        &[
            r#"<Input name="overrideBleedStackPotential" number="10"/>"#,
            r#"<Input name="enemyArmour" number="0"/>"#,
        ],
    )?;
    let natural_stacks = overridden.stat("Speed") * overridden.stat("BleedDuration");
    assert_eq!(overridden.stat("BleedStackPotential"), 10.0);
    assert!((overridden.stat("BleedStacks") - natural_stacks).abs() < 1e-9);

    // Even when physical base damage is converted away so `base_dps == 0`, upstream emits
    // `BleedStackPotential` and `BleedRollAverage` before the `baseBleedDps > 0` guard.
    let zero_dps = eval_bleed(
        &[
            "Hits can't be Evaded",
            "Never deal Critical Strikes",
            "100% chance to cause Bleeding on Hit",
            "100% of Physical Damage Converted to Fire Damage",
        ],
        &[r#"<Input name="enemyArmour" number="0"/>"#],
    )?;
    assert!(!zero_dps.stats.contains_key("BleedDPS"));
    assert!(zero_dps.stats.contains_key("BleedStackPotential"));
    assert!(zero_dps.stats.contains_key("BleedRollAverage"));
    Ok(())
}

#[test]
fn enemy_crushed_increases_bleed_and_impale_damage() -> TestResult {
    let gear = bleed_sword();
    let nodes = [
        Node(START, "Marauder", "class_start", &[]),
        Node(
            2,
            "Bleed",
            "notable",
            &[
                "Hits can't be Evaded",
                "Never deal Critical Strikes",
                "100% chance to cause Bleeding on Hit",
                "100% chance to Impale Enemies on Hit",
            ],
        ),
    ];
    let run_with = |crushed: bool| {
        let crushed_input = r#"<Input name="conditionEnemyCrushed" boolean="true"/>"#;
        let mut config = vec![
            r#"<Input name="conditionEnemyMoving" boolean="true"/>"#,
            r#"<Input name="enemyPhysicalReduction" number="30"/>"#,
            r#"<Input name="enemyArmour" number="0"/>"#,
        ];
        if crushed {
            config.push(crushed_input);
        }
        run(
            &Spec {
                gear: &gear,
                skill: true,
                nodes: &[2],
                config: &config,
                ..Spec::default()
            },
            &nodes,
        )
    };
    let plain = run_with(false)?;
    let crushed = run_with(true)?;
    // Crushed lowers 30 percent physical damage reduction to 15, so damage grows by 0.85 / 0.7.
    let ratio = 0.85 / 0.7;
    assert!((crushed.stat("BleedDPS") / plain.stat("BleedDPS") - ratio).abs() < 1e-9);
    assert!((crushed.stat("ImpaleDPS") / plain.stat("ImpaleDPS") - ratio).abs() < 1e-9);
    Ok(())
}

#[test]
fn configured_impale_stacks_include_zero_and_respect_the_cap() -> TestResult {
    let nodes = [
        START_NODE,
        Node(
            2,
            "Impale",
            "notable",
            &[
                "100% chance to Impale Enemies on Hit",
                "Hits can't be Evaded",
            ],
        ),
    ];
    let gear = bleed_sword();
    let evaluate = |stacks: &str| {
        run(
            &Spec {
                gear: &gear,
                skill: true,
                nodes: &[2],
                config: &[r#"<Input name="enemyArmour" number="0"/>"#, stacks],
                ..Spec::default()
            },
            &nodes,
        )
    };
    let default = evaluate("")?;
    assert_eq!(default.stat("ImpaleStacks"), 5.0);
    assert!(default.stat("ImpaleDPS") > 0.0);
    // A huge count such as 2^60 caps to the maximum instead of cancelling it.
    for (input, expected) in [(0_u64, 0.0), (2, 2.0), (10, 5.0), (1 << 60, 5.0)] {
        let stacks = format!(r#"<Input name="multiplierImpalesOnEnemy" number="{input}"/>"#);
        let out = evaluate(&stacks)?;
        assert_eq!(out.stat("ImpaleStacks"), expected);
        assert!((out.stat("ImpaleDPS") / default.stat("ImpaleDPS") - expected / 5.0).abs() < 1e-9);
    }
    Ok(())
}

#[test]
fn impale_duration_scales_with_enemy_debuff_expiration() -> TestResult {
    let mut bundle = data()?;
    let consts = constants()?;
    add_skill(
        &mut bundle,
        &SkillSpec {
            types: &["Spell", "Hex", "AppliesCurse"],
            mod_type: "MORE",
            tags: json!([{"type": "GlobalEffect", "effectType": "Curse"}]),
            ..SkillSpec::spell(
                "SlowCurse",
                "debuff_time_passed_+%_on_enemy",
                [-50.0, -50.0],
                "BuffExpireFaster",
            )
        },
    )?;
    let gear = [Gear {
        slot: "Weapon 1",
        text: item("Rusted Sword", &["Quality: 0"]),
    }];
    let plain_group = "<Skill enabled=\"true\" mainActiveSkill=\"1\" slot=\"\">\
                       <Gem nameSpec=\"TestStrike\" level=\"1\" quality=\"0\" enabled=\"true\" count=\"1\"/>\
                       </Skill>";
    let cursed_group = format!(
        "{plain_group}<Skill enabled=\"true\" slot=\"\">\
         <Gem nameSpec=\"SlowCurse\" level=\"1\" quality=\"0\" enabled=\"true\" count=\"1\"/>\
         </Skill>"
    );
    let run_groups = |groups: &str| {
        eval_main(
            &bundle,
            &consts,
            &Spec {
                gear: &gear,
                groups,
                config: &[r#"<Input name="enemyIsBoss" string="None"/>"#],
                ..Spec::default()
            },
            &[START_NODE],
        )
    };
    let plain = run_groups(plain_group)?;
    let cursed = run_groups(&cursed_group)?;
    let tick: f64 = 1.0 / 0.033;
    // 50% slower expiration doubles the 8s base impale duration to 16s before tick rounding.
    assert!((plain.stat("ImpaleDuration") - (8.0 * tick).ceil() / tick).abs() < 1e-6);
    assert!((cursed.stat("ImpaleDuration") - (16.0 * tick).ceil() / tick).abs() < 1e-6);
    Ok(())
}

#[test]
fn dual_wielding_combines_impale_stored_hit_avg_across_both_hands() -> TestResult {
    let nodes = [
        START_NODE,
        Node(2, "NoCrit", "notable", &["Never deal Critical Strikes"]),
    ];
    let mh_text = item(
        "Rusted Sword",
        &["Quality: 0", "Adds 100 to 100 Physical Damage"],
    );
    let oh_text = item("Rusted Sword", &["Quality: 0"]);
    let mh_only = [Gear {
        slot: "Weapon 1",
        text: mh_text.clone(),
    }];
    let oh_only_gear = [Gear {
        slot: "Weapon 1",
        text: oh_text.clone(),
    }];
    let dual = [
        Gear {
            slot: "Weapon 1",
            text: mh_text,
        },
        Gear {
            slot: "Weapon 2",
            text: oh_text,
        },
    ];
    let run = |gear: &[Gear]| {
        run(
            &Spec {
                gear,
                skill: true,
                nodes: &[2],
                ..Spec::default()
            },
            &nodes,
        )
    };
    let single = run(&mh_only)?;
    let oh_only = run(&oh_only_gear)?;
    let both = run(&dual)?;
    let expected = f64::midpoint(
        single.stat("impaleStoredHitAvg"),
        oh_only.stat("impaleStoredHitAvg"),
    );
    assert!(
        (both.stat("impaleStoredHitAvg") - expected).abs() < 1.0,
        "expected {expected}, got {}",
        both.stat("impaleStoredHitAvg")
    );
    Ok(())
}

#[test]
fn impale_dps_scales_with_enemy_hit_damage_taken_modifiers() -> TestResult {
    let gear = bleed_sword();
    let run_impale = |debuff_names: &[&'static str]| {
        let mut bundle = data()?;
        let mut groups = String::new();
        for (i, name) in debuff_names.iter().enumerate() {
            let id = format!("ImpaleDebuff{i}");
            add_skill(
                &mut bundle,
                &SkillSpec {
                    types: &["Spell"],
                    mod_type: "INC",
                    tags: json!([{"type": "GlobalEffect", "effectType": "Debuff"}]),
                    ..SkillSpec::spell(&id, &format!("impale_debuff_{i}"), [20.0, 20.0], name)
                },
            )?;
            let skill = bundle
                .skills
                .iter_mut()
                .find(|s| s.id == id)
                .ok_or("missing debuff")?;
            let hit_flag = u32::try_from(ModFlags::HIT.bits())?;
            skill.stat_sets[0].stat_map.values_mut().for_each(|entry| {
                for m in &mut entry.mods {
                    m.flags = hit_flag;
                }
            });
            write!(
                groups,
                "<Skill enabled=\"true\" slot=\"\"><Gem nameSpec=\"{id}\" skillId=\"{id}\" \
                 level=\"1\" quality=\"0\" enabled=\"true\" count=\"1\" \
                 enableGlobal1=\"true\"/></Skill>"
            )?;
        }
        let nodes = [
            START_NODE,
            Node(
                2,
                "Impale",
                "notable",
                &[
                    "Hits can't be Evaded",
                    "Never deal Critical Strikes",
                    "100% chance to Impale Enemies on Hit",
                ],
            ),
        ];
        eval_main(
            &bundle,
            &constants()?,
            &Spec {
                gear: &gear,
                skill: true,
                groups: &groups,
                nodes: &[2],
                config: &[r#"<Input name="enemyArmour" number="0"/>"#],
                ..Spec::default()
            },
            &nodes,
        )
    };
    let base = run_impale(&[])?;
    let hit_taken = run_impale(&["DamageTaken", "PhysicalDamageTaken", "ReflectedDamageTaken"])?;
    // Each of the three HIT-flagged enemy damage taken mods adds +20% -> +60% total (1.6x).
    assert!((hit_taken.stat("ImpaleDPS") / base.stat("ImpaleDPS") - 1.6).abs() < 1e-6);
    Ok(())
}

#[test]
fn a_spell_without_physical_damage_still_impales() -> TestResult {
    // Upstream needs only a skill that can deal physical damage (`CalcOffence.lua:5647`). Herald
    // of Ice with Impale Support gives `ImpaleDPS` 0 and `ImpaleStacks` 5 upstream.
    let mut bundle = data()?;
    add_skill(
        &mut bundle,
        &SkillSpec::spell("FireBolt", "spell_min_fire", [100.0, 100.0], "FireMin"),
    )?;
    let node = Node(
        2,
        "Impale",
        "notable",
        &["100% chance to Impale Enemies on Hit"],
    );
    let spec = Spec {
        groups: &crate::calc::fixtures::spell_group("FireBolt", 1),
        nodes: &[2],
        ..Spec::default()
    };
    let out = eval_main(
        &bundle,
        &constants()?,
        &spec,
        &[Node(START, "Marauder", "class_start", &[]), node],
    )?;
    assert_eq!(out.stats.get("ImpaleDPS"), Some(&0.0));
    assert_eq!(out.stat("ImpaleStacks"), 5.0);
    assert_eq!(out.stat("WithImpaleDPS"), out.stat("TotalDPS"));
    Ok(())
}
