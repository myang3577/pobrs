//! Main skill offence.

use serde_json::json;

use super::clusters_ailments::make_spell_skill;
use super::wave4_defence_cluster_fixes::eval_main;
use crate::{Gear, Node, START, Spec, TestResult, aura_gem, base_json, constants, data, item, run};

const START_NODE: Node = Node(START, "Marauder", "class_start", &[]);

#[test]
fn attack_skill_speed_crit_and_damage() -> TestResult {
    let gear = [Gear {
        slot: "Weapon 1",
        text: item("Rusted Sword", &["Quality: 0", "Physical Damage: 15"]),
    }];
    let spec = Spec {
        gear: &gear,
        skill: true,
        ..Spec::default()
    };
    let out = run(&spec, &[START_NODE])?;
    assert_eq!(out.stat("Speed"), 1.5);
    assert_eq!(out.stat("CritChance"), 5.0);
    assert_eq!(out.stat("CritMultiplier"), 1.5);
    // 6 percent increased melee physical damage from 32 Strength.
    // The physical hit rounds to whole numbers: 15 * 1.06 = 15.9.
    let hit = 16.0 * (1.0 + 0.05 * 0.5);
    let chance = out.stat("AccuracyHitChance");
    assert!((5.0..=100.0).contains(&chance));
    assert!((out.stat("AverageDamage") - hit * chance / 100.0).abs() < 1e-9);
    assert!((out.stat("TotalDPS") - out.stat("AverageDamage") * 1.5).abs() < 1e-9);
    Ok(())
}

#[test]
fn build_without_skill_has_no_offence_stats() -> TestResult {
    let out = run(&Spec::default(), &[START_NODE])?;
    assert!(!out.stats.contains_key("TotalDPS"));
    Ok(())
}

#[test]
fn p1_3_19_weapon_flags_do_not_leak_to_spells_and_cover_1h_unarmed() -> TestResult {
    let mut bundle = data()?;
    let consts = constants()?;
    bundle
        .gems
        .push(serde_json::from_value(aura_gem("FireHit", false))?);
    bundle
        .skills
        .push(serde_json::from_value(make_spell_skill("FireHit", "Fire"))?);
    bundle.bases.push(serde_json::from_value(base_json(
        "Driftwood Wand",
        "Wand",
        &json!(null),
        &json!({
            "phys_min": 5, "phys_max": 10, "fire_min": 0, "fire_max": 0,
            "cold_min": 0, "cold_max": 0, "lightning_min": 0, "lightning_max": 0,
            "chaos_min": 0, "chaos_max": 0, "crit_chance_base": 7.0,
            "attack_rate_base": 1.4, "range": 120, "reload_time_base": null
        }),
    ))?);
    let nodes = [
        START_NODE,
        Node(
            2,
            "WeaponMods",
            "notable",
            &[
                "Hits can't be Evaded",
                "100% increased Damage with Wands",
                "100% increased Damage with One Handed Weapons",
                "100% increased Damage with Unarmed Attacks",
            ],
        ),
    ];
    let wand_gear = [Gear {
        slot: "Weapon 1",
        text: item("Driftwood Wand", &["Quality: 0"]),
    }];
    let spell_group = "<Skill enabled=\"true\" mainActiveSkill=\"1\" slot=\"\">\
                       <Gem nameSpec=\"FireHit\" level=\"1\" quality=\"0\" enabled=\"true\" count=\"1\"/>\
                       </Skill>";
    let spell_out = eval_main(
        &bundle,
        &consts,
        &Spec {
            gear: &wand_gear,
            nodes: &[2],
            groups: spell_group,
            config: &[r#"<Input name="enemyFireResist" number="0"/>"#],
            ..Spec::default()
        },
        &nodes,
    )?;
    // Spell with a Wand does NOT get "+100% increased Damage with Wands" -> stays at base 10.0.
    assert_eq!(spell_out.stat("FireHitAverage"), 10.0);

    let sword_gear = [Gear {
        slot: "Weapon 1",
        text: item(
            "Rusted Sword",
            &["Quality: 0", "Adds 90 to 80 Physical Damage"],
        ),
    }];
    let sword_out = eval_main(
        &bundle,
        &consts,
        &Spec {
            gear: &sword_gear,
            skill: true,
            nodes: &[2],
            ..Spec::default()
        },
        &nodes,
    )?;
    assert_eq!(sword_out.stat("PhysicalHitAverage"), 206.0);

    let unarmed_out = eval_main(
        &bundle,
        &consts,
        &Spec {
            skill: true,
            nodes: &[2],
            ..Spec::default()
        },
        &nodes,
    )?;
    // Marauder unarmed: 2..8 * 2.06 = round(4.12)..round(16.48) = 4..16 -> avg 10.0.
    assert_eq!(unarmed_out.stat("PhysicalHitAverage"), 10.0);
    Ok(())
}

#[test]
fn lucky_critical_strike_chance_rolls_twice() -> TestResult {
    let gear = [Gear {
        slot: "Weapon 1",
        text: item("Rusted Sword", &["Quality: 0", "Physical Damage: 15"]),
    }];
    let crit = |config: &[&str]| -> Result<(f64, f64), Box<dyn std::error::Error>> {
        let spec = Spec {
            gear: &gear,
            skill: true,
            config,
            ..Spec::default()
        };
        let out = run(&spec, &[START_NODE])?;
        Ok((out.stat("PreEffectiveCritChance"), out.stat("CritChance")))
    };
    let (plain_pre, plain) = crit(&[])?;
    let lucky = [r#"<Input name="customMods" string="Your Critical Strike Chance is Lucky"/>"#];
    let (lucky_pre, lucky_chance) = crit(&lucky)?;
    // The pre-effective chance ignores luck: 5 percent becomes 1 - 0.95^2 = 9.75 percent.
    assert_eq!(lucky_pre, plain_pre);
    let accuracy_chance = plain / plain_pre;
    assert!((lucky_chance - 9.75 * accuracy_chance).abs() < 1e-9);
    Ok(())
}
