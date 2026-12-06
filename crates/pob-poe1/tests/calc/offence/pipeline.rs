//! Support gems, damage conversion, enemy mitigation, hit chance, and `TotalEHP`.

use serde_json::json;

use crate::calc::fixtures::{
    START_NODE, SkillSpec, add_skill, assert_ratio, eval_main, spell_group,
};
use crate::{Gear, Node, Spec, TestResult, constants, data, item, run_with_constants};

fn sword() -> [Gear; 1] {
    [Gear {
        slot: "Weapon 1",
        text: item("Rusted Sword", &["Quality: 0"]),
    }]
}

fn gem(name: &str) -> String {
    format!("<Gem nameSpec=\"{name}\" level=\"1\" quality=\"0\" enabled=\"true\" count=\"1\"/>")
}

#[test]
fn linked_support_gems_scale_main_skill_damage() -> TestResult {
    let gear = sword();
    let base = Spec {
        gear: &gear,
        skill: true,
        ..Spec::default()
    };
    let plain = run_with_constants(&base, &[START_NODE])?;
    let more = gem("Brutality");
    let linked = Spec {
        gems: &more,
        ..base
    };
    let out = run_with_constants(&linked, &[START_NODE])?;
    // 30 percent more damage, and the physical hit rounds to whole numbers.
    let expected: f64 = 16.0 * 1.3;
    assert!(out.stat("PhysicalHitAverage") > plain.stat("PhysicalHitAverage"));
    assert!((out.stat("PhysicalHitAverage") - expected.round()).abs() <= 1.0);
    Ok(())
}

#[test]
fn added_damage_from_a_support_uses_the_added_damage_multiplier() -> TestResult {
    let gear = sword();
    let extra = gem("Added Fire");
    let spec = Spec {
        gear: &gear,
        skill: true,
        gems: &extra,
        ..Spec::default()
    };
    let out = run_with_constants(&spec, &[START_NODE])?;
    // 10 to 20 added fire damage at the default effectiveness of 1.
    assert_eq!(out.stat("FireHitAverage"), 15.0);
    Ok(())
}

#[test]
fn physical_converts_to_fire_and_enemy_resistance_and_penetration_apply() -> TestResult {
    let gear = sword();
    let node = Node(
        2,
        "Convert",
        "normal",
        &[
            "50% of Physical Damage Converted to Fire Damage",
            "Damage Penetrates 20% Fire Resistance",
        ],
    );
    let spec = Spec {
        gear: &gear,
        skill: true,
        nodes: &[2],
        config: &[r#"<Input name="enemyFireResist" number="50"/>"#],
        ..Spec::default()
    };
    let out = run_with_constants(&spec, &[START_NODE, node])?;
    // The sword has 10 to 20 physical damage, and 6 percent increased from Strength: 16. Half
    // becomes fire. The enemy has 50 percent fire resistance, reduced by 20 percent penetration.
    assert_eq!(out.stat("PhysicalHitAverage"), 8.0);
    assert!((out.stat("FireHitAverage") - 8.0 * 0.7).abs() < 1e-9);
    Ok(())
}

#[test]
fn inevitable_judgement_and_higher_cold_resistance_apply_per_hit() -> TestResult {
    let gear = sword();
    let elements = Node(
        2,
        "Added Damage",
        "normal",
        &["Adds 100 to 100 Cold Damage", "Adds 100 to 100 Fire Damage"],
    );
    let judgement = Node(
        3,
        "Inevitable Judgement",
        "notable",
        &[
            "Critical Strikes ignore Enemy Monster Elemental Resistances",
            "Non-Critical Strikes penetrate 10% of Enemy Elemental Resistances",
            "Your Hits treat Cold Resistance as 10% higher than actual value",
        ],
    );
    let config = [
        r#"<Input name="enemyColdResist" number="50"/>"#,
        r#"<Input name="enemyFireResist" number="50"/>"#,
    ];
    let spec = Spec {
        gear: &gear,
        skill: true,
        nodes: &[2],
        config: &config,
        ..Spec::default()
    };
    let nodes = &[START_NODE, elements, judgement];
    let base = run_with_constants(&spec, nodes)?;
    let spec = Spec {
        nodes: &[2, 3],
        ..spec
    };
    let out = run_with_constants(&spec, nodes)?;
    for (key, ratio) in [
        ("FireHitAverage", 1.2),
        ("ColdHitAverage", 1.0),
        ("FireCritAverage", 2.0),
        ("ColdCritAverage", 2.0),
    ] {
        assert_ratio(out.stat(key), base.stat(key), ratio);
    }
    Ok(())
}

#[test]
fn the_taming_scales_elemental_hits_and_ignite_per_enemy_ailment() -> TestResult {
    let gear = sword();
    let fire = Node(
        2,
        "Ignite",
        "normal",
        &["Adds 100 to 100 Fire Damage", "100% chance to Ignite"],
    );
    let taming = Node(
        3,
        "The Taming",
        "normal",
        &[
            "40% increased Elemental Damage with Hits and Ailments for each type of Elemental Ailment on Enemy",
        ],
    );
    let spec = Spec {
        gear: &gear,
        skill: true,
        nodes: &[2, 3],
        ..Spec::default()
    };
    let nodes = &[START_NODE, fire, taming];
    let plain = run_with_constants(&spec, nodes)?;
    let config = [
        r#"<Input name="conditionEnemyFrozen" boolean="true"/>"#,
        r#"<Input name="conditionEnemyChilled" boolean="true"/>"#,
    ];
    let affected = run_with_constants(
        &Spec {
            config: &config,
            ..spec
        },
        nodes,
    )?;
    for key in ["FireHitAverage", "IgniteDPS"] {
        assert_ratio(affected.stat(key), plain.stat(key), 1.8);
    }
    assert_eq!(
        affected.stat("PhysicalHitAverage"),
        plain.stat("PhysicalHitAverage")
    );
    Ok(())
}

#[test]
fn iron_will_applies_strength_to_spell_hits() -> TestResult {
    let mut bundle = data()?;
    add_skill(
        &mut bundle,
        &SkillSpec::spell("TestSpell", "spell_min_fire", [100.0, 100.0], "FireMin"),
    )?;
    let node = Node(
        2,
        "Iron Will",
        "keystone",
        &["Strength's Damage bonus applies to all Spell Damage as well"],
    );
    let groups = spell_group("TestSpell", 1);
    let spec = Spec {
        groups: &groups,
        ..Spec::default()
    };
    let consts = constants()?;
    let nodes = &[START_NODE, node];
    let plain = eval_main(&bundle, &consts, &spec, nodes)?;
    let with_iron_will = eval_main(
        &bundle,
        &consts,
        &Spec {
            nodes: &[2],
            ..spec
        },
        nodes,
    )?;
    assert_eq!(plain.stat("Str"), 32.0);
    assert_ratio(
        with_iron_will.stat("FireHitAverage"),
        plain.stat("FireHitAverage"),
        1.06,
    );
    Ok(())
}

#[test]
fn hit_chance_includes_enemy_block() -> TestResult {
    let gear = sword();
    let spec = Spec {
        gear: &gear,
        skill: true,
        config: &[r#"<Input name="enemyBlockChance" number="40"/>"#],
        ..Spec::default()
    };
    let out = run_with_constants(&spec, &[START_NODE])?;
    assert_eq!(out.stat("AccuracyHitChance"), 100.0);
    assert!((out.stat("HitChance") - 60.0).abs() < 1e-9);
    Ok(())
}

#[test]
fn total_ehp_follows_the_configured_enemy_damage() -> TestResult {
    let config = [
        r#"<Input name="enemyPhysicalDamage" number="100"/>"#,
        r#"<Input name="enemyLightningDamage" number="100"/>"#,
        r#"<Input name="enemyColdDamage" number="100"/>"#,
        r#"<Input name="enemyFireDamage" number="100"/>"#,
        r#"<Input name="enemyChaosDamage" number="100"/>"#,
        r#"<Input name="enemyCritChance" number="0"/>"#,
    ];
    let spec = Spec {
        config: &config,
        ..Spec::default()
    };
    let out = run_with_constants(&spec, &[START_NODE])?;
    assert_eq!(out.stat("totalEnemyDamageIn"), 500.0);
    let hits = out.stat("TotalNumberOfHits");
    assert!(hits > 0.0);
    assert!((out.stat("TotalEHP") - hits * 500.0).abs() < 1e-6);
    Ok(())
}

#[test]
fn weapon_accuracy_only_applies_to_that_hand() -> TestResult {
    let main = [Gear {
        slot: "Weapon 1",
        text: item("Rusted Sword", &["+100 to Accuracy Rating"]),
    }];
    let off = [
        Gear {
            slot: "Weapon 1",
            text: item("Rusted Sword", &["Quality: 0"]),
        },
        Gear {
            slot: "Weapon 2",
            text: item("Rusted Sword", &["+100 to Accuracy Rating"]),
        },
    ];
    let run = |gear: &[Gear]| {
        let spec = Spec {
            gear,
            skill: true,
            ..Spec::default()
        };
        run_with_constants(&spec, &[START_NODE])
    };
    let plain = run(&off)?.stat("Accuracy");
    assert_eq!(run(&main)?.stat("Accuracy"), plain + 100.0);
    Ok(())
}

#[test]
fn spell_with_bifurcate_crit_emits_crit_bifurcates() -> TestResult {
    let mut bundle = data()?;
    let consts = constants()?;
    add_skill(
        &mut bundle,
        &SkillSpec::spell(
            "CritSpell",
            "spell_minimum_base_cold_damage",
            [100.0, 100.0],
            "ColdMin",
        ),
    )?;
    let skill = bundle
        .skills
        .iter_mut()
        .find(|s| s.id == "CritSpell")
        .ok_or("missing CritSpell")?;
    skill.base_mods.push(serde_json::from_value(json!({
        "name": "BifurcateCrit",
        "mod_type": "FLAG",
        "value": true,
        "flags": 0,
        "keyword_flags": 0,
        "tags": []
    }))?);
    skill.base_mods.push(serde_json::from_value(json!({
        "name": "CritChance",
        "mod_type": "OVERRIDE",
        "value": 50.0,
        "flags": 0,
        "keyword_flags": 0,
        "tags": []
    }))?);
    let group = "<Skill enabled=\"true\" mainActiveSkill=\"1\" slot=\"\">\
                 <Gem nameSpec=\"CritSpell\" level=\"1\" quality=\"0\" enabled=\"true\" count=\"1\"/>\
                 </Skill>";
    let out = eval_main(
        &bundle,
        &consts,
        &Spec {
            groups: group,
            ..Spec::default()
        },
        &[START_NODE],
    )?;
    // 50% pre-bifurcate -> 75% effective crit, 25% double crit -> 1 + 25/75 = 4/3.
    assert!((out.stat("PreBifurcateCritChance") - 50.0).abs() < 1e-6);
    assert!((out.stat("CritChance") - 75.0).abs() < 1e-6);
    assert!((out.stat("CritBifurcates") - (1.0 + 1.0 / 3.0)).abs() < 1e-6);
    Ok(())
}

#[test]
fn energy_shield_protects_mana_flag_on_gemless_builds() -> TestResult {
    let nodes = [
        START_NODE,
        Node(
            2,
            "Eldritch Battery",
            "keystone",
            &[
                "Spend Energy Shield before Mana for Skill Mana Costs",
                "Energy Shield protects Mana instead of Life",
                "50% less Energy Shield Recharge Rate",
            ],
        ),
    ];
    let without_eb = run_with_constants(&Spec::default(), &nodes)?;
    assert!(!without_eb.flags.contains_key("EnergyShieldProtectsMana"));

    let with_eb = run_with_constants(
        &Spec {
            nodes: &[2],
            ..Spec::default()
        },
        &nodes,
    )?;
    assert_eq!(with_eb.flags.get("EnergyShieldProtectsMana"), Some(&true));
    Ok(())
}

#[test]
fn iron_will_with_crown_of_eyes_does_not_double_dip_strength_melee_damage() -> TestResult {
    let nodes = [
        START_NODE,
        Node(
            2,
            "Iron Will",
            "keystone",
            &["Strength's Damage bonus applies to all Spell Damage as well"],
        ),
        Node(
            3,
            "Crown of Eyes",
            "notable",
            &["Attacks have 150% Arcane Might"],
        ),
        Node(4, "Strength Only", "notable", &["+68 to Strength"]),
    ];
    let gear = sword();
    let base = run_with_constants(
        &Spec {
            nodes: &[4],
            gear: &gear,
            skill: true,
            ..Spec::default()
        },
        &nodes,
    )?;
    // 100 Str = +20% melee phys. With Iron Will + 150% Arcane Might: 30% (not 20% + 30%).
    let combined = run_with_constants(
        &Spec {
            nodes: &[2, 3, 4],
            gear: &gear,
            skill: true,
            ..Spec::default()
        },
        &nodes,
    )?;
    assert_eq!(base.stat("Str"), 100.0);
    assert_eq!(combined.stat("Str"), 100.0);
    assert_ratio(
        combined.stat("PhysicalHitAverage"),
        base.stat("PhysicalHitAverage"),
        1.30 / 1.20,
    );
    Ok(())
}

#[test]
fn weapon_double_damage_to_chilled_enemies_applies_to_that_hand() -> TestResult {
    let double_mod = "Attacks with this Weapon deal Double Damage to Chilled Enemies";
    let main_only = [Gear {
        slot: "Weapon 1",
        text: item("Rusted Sword", &[double_mod]),
    }];
    let chilled = r#"<Input name="conditionEnemyChilled" boolean="true"/>"#;
    let unchilled = run_with_constants(
        &Spec {
            gear: &main_only,
            skill: true,
            ..Spec::default()
        },
        &[START_NODE],
    )?;
    let vs_chilled = run_with_constants(
        &Spec {
            gear: &main_only,
            skill: true,
            config: &[chilled],
            ..Spec::default()
        },
        &[START_NODE],
    )?;
    assert_ratio(
        vs_chilled.stat("AverageDamage"),
        unchilled.stat("AverageDamage"),
        2.0,
    );
    // Placed on the off-hand weapon, it doubles off-hand hits (1.5x average across both hands).
    let off_hand_only = [
        Gear {
            slot: "Weapon 1",
            text: item("Rusted Sword", &[]),
        },
        Gear {
            slot: "Weapon 2",
            text: item("Rusted Sword", &[double_mod]),
        },
    ];
    let dual_unchilled = run_with_constants(
        &Spec {
            gear: &off_hand_only,
            skill: true,
            ..Spec::default()
        },
        &[START_NODE],
    )?;
    let dual_chilled = run_with_constants(
        &Spec {
            gear: &off_hand_only,
            skill: true,
            config: &[chilled],
            ..Spec::default()
        },
        &[START_NODE],
    )?;
    assert_ratio(
        dual_chilled.stat("AverageDamage"),
        dual_unchilled.stat("AverageDamage"),
        1.5,
    );
    Ok(())
}
