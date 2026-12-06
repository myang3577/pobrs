//! Support gems, damage conversion, enemy mitigation, hit chance, and `TotalEHP`.

use serde_json::json;

use crate::calc::fixtures::{START_NODE, SkillSpec, add_skill, eval_main};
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
