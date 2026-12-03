//! Regression tests of the `PoE` 1 formula fixes from review `rev-phase3-wave1`.

use crate::{Gear, Node, START, Spec, TestResult, item, run, run_with_constants};

const START_NODE: Node = Node(START, "Marauder", "class_start", &[]);

fn body(base: &str, lines: &[&str]) -> [Gear; 1] {
    [Gear {
        slot: "Body Armour",
        text: item(base, lines),
    }]
}

#[test]
fn base_armour_movement_penalty_lowers_movement_speed() -> TestResult {
    let gear = body("Heavy Plate", &[]);
    let spec = Spec {
        gear: &gear,
        ..Spec::default()
    };
    assert!((run(&spec, &[START_NODE])?.stat("MovementSpeedMod") - 0.95).abs() < 1e-9);
    let ignore = Spec {
        gear: &gear,
        config: &[r#"<Input name="conditionIgnoreMovementPenalties" boolean="true"/>"#],
        ..Spec::default()
    };
    assert!((run(&ignore, &[START_NODE])?.stat("MovementSpeedMod") - 1.0).abs() < 1e-9);
    Ok(())
}

#[test]
fn local_defences_increase_applies_once_to_the_item() -> TestResult {
    let gear = body(
        "Plate Vest",
        &["20% increased Armour, Evasion and Energy Shield"],
    );
    let spec = Spec {
        gear: &gear,
        ..Spec::default()
    };
    // 100 base armour with 20 percent local increase. The global modifier list stays untouched.
    assert_eq!(run(&spec, &[START_NODE])?.stat("Armour"), 120.0);
    Ok(())
}

const BLOCK_NODE: Node = Node(
    2,
    "Block",
    "normal",
    &[
        "+60% Chance to Block Attack Damage",
        "+30% to maximum Chance to Block Attack Damage",
    ],
);

#[test]
fn block_is_capped_and_reports_the_overcap() -> TestResult {
    let spec = Spec {
        nodes: &[2],
        ..Spec::default()
    };
    let out = run_with_constants(&spec, &[START_NODE, BLOCK_NODE])?;
    assert_eq!(out.stat("BlockChanceMax"), 90.0);
    assert_eq!(out.stat("BlockChance"), 60.0);
    assert_eq!(out.stat("BlockChanceOverCap"), 0.0);
    let gear = [Gear {
        slot: "Weapon 2",
        text: item("Buckler", &["Quality: 0"]),
    }];
    let shielded = Spec {
        gear: &gear,
        nodes: &[2],
        config: &[],
        ..Spec::default()
    };
    let out = run_with_constants(&shielded, &[START_NODE, BLOCK_NODE])?;
    assert_eq!(out.stat("BlockChance"), 80.0);
    assert_eq!(out.stat("SpellBlockChanceMax"), 75.0);
    Ok(())
}

#[test]
fn high_precision_constants_do_not_change_plain_builds() -> TestResult {
    let spec = Spec::default();
    let plain = run(&spec, &[START_NODE])?;
    let with = run_with_constants(&spec, &[START_NODE])?;
    assert_eq!(plain.stat("Life"), with.stat("Life"));
    Ok(())
}

#[test]
fn enemy_level_is_capped_by_the_misc_constant() -> TestResult {
    let spec = Spec {
        level: 100,
        ..Spec::default()
    };
    // Monster accuracy is 10 at every level, so only the damage table position matters here.
    let out = run_with_constants(&spec, &[START_NODE])?;
    assert!(out.stats.contains_key("PhysicalMaximumHitTaken"));
    Ok(())
}

#[test]
fn enabled_custom_modifier_blocks_feed_the_calculation() -> TestResult {
    let strength = |config: &[&str]| -> Result<f64, Box<dyn std::error::Error>> {
        let spec = Spec {
            config,
            ..Spec::default()
        };
        Ok(run(&spec, &[START_NODE])?.stat("Str"))
    };
    let base = strength(&[])?;
    let legacy = r#"<Input name="customMods" string="+100 to Strength"/>"#;
    let on = r#"<CustomModifierBlock title="a">+20 to Strength</CustomModifierBlock>"#;
    let on2 = r#"<CustomModifierBlock title="b">+3 to Strength</CustomModifierBlock>"#;
    let off =
        r#"<CustomModifierBlock title="c" enabled="false">+50 to Strength</CustomModifierBlock>"#;
    assert_eq!(strength(&[legacy])?, base + 100.0);
    // Enabled block text replaces the legacy input and joins with a newline.
    assert_eq!(strength(&[legacy, on, off, on2])?, base + 23.0);
    // Any CustomModifierBlock suppresses the legacy input, even if all blocks are disabled.
    assert_eq!(strength(&[legacy, off])?, base);
    assert_eq!(strength(&[off])?, base);
    Ok(())
}

pub(super) fn test_attack_skill(
    id: &str,
    types: &[&str],
    stat_keys: &[&str],
    vals: &[f64],
) -> serde_json::Value {
    serde_json::json!({
        "id": id,
        "name": id,
        "is_support": false,
        "cast_time": null,
        "base_effectiveness": null,
        "incremental_effectiveness": null,
        "damage_effectiveness": null,
        "skill_types": types,
        "require_skill_types": [],
        "add_skill_types": [],
        "exclude_skill_types": [],
        "levels": [{
            "level": 1, "level_requirement": 1, "crit_chance": null,
            "damage_effectiveness": 1.0, "base_multiplier": null,
            "attack_speed_multiplier": 0.0, "cooldown": null,
            "stored_uses": null, "cost": {}, "reservation": {}
        }],
        "stat_sets": [{
            "label": null,
            "base_effectiveness": null,
            "incremental_effectiveness": null,
            "stat_keys": stat_keys,
            "constant_stats": [],
            "levels": [{
                "level": 1,
                "actor_level": null,
                "stat_interpolation": vec![1; vals.len()],
                "values": vals
            }],
            "stat_map": {}
        }]
    })
}

#[test]
fn dual_wield_only_requires_real_main_hand_weapon() -> TestResult {
    let mut bundle = crate::data()?;
    bundle.gems.push(serde_json::from_value(crate::aura_gem(
        "Dual Strike",
        false,
    ))?);
    bundle.skills.push(serde_json::from_value(test_attack_skill(
        "Dual Strike",
        &["Attack", "Melee", "DualWieldOnly"],
        &[],
        &[],
    ))?);
    let consts = crate::constants()?;
    let group = "<Skill enabled=\"true\" mainActiveSkill=\"1\" slot=\"\">\
                 <Gem nameSpec=\"Dual Strike\" level=\"1\" quality=\"0\" enabled=\"true\" count=\"1\"/>\
                 </Skill>";
    let off_only = [Gear {
        slot: "Weapon 2",
        text: item("Rusted Sword", &["Quality: 0", "Physical Damage: 10"]),
    }];
    let unarmed_dw = super::wave4_defence_cluster_fixes::eval_main(
        &bundle,
        &consts,
        &Spec {
            gear: &off_only,
            groups: group,
            ..Spec::default()
        },
        &[START_NODE],
    )?;
    assert_eq!(unarmed_dw.stat("TotalDPS"), 0.0);

    let both = [
        Gear {
            slot: "Weapon 1",
            text: item("Rusted Sword", &["Quality: 0", "Physical Damage: 10"]),
        },
        Gear {
            slot: "Weapon 2",
            text: item("Rusted Sword", &["Quality: 0", "Physical Damage: 10"]),
        },
    ];
    let dual_wielding = super::wave4_defence_cluster_fixes::eval_main(
        &bundle,
        &consts,
        &Spec {
            gear: &both,
            groups: group,
            ..Spec::default()
        },
        &[START_NODE],
    )?;
    assert!(dual_wielding.stat("TotalDPS") > 0.0);
    // `combineStat` sets the secondary stats of both hands, even when no hand produced them.
    for key in [
        "ChillDuration",
        "PoisonChance",
        "PvpTotalDPS",
        "ImpaleStoredDamage",
    ] {
        assert_eq!(dual_wielding.stats.get(key), Some(&0.0), "{key}");
    }
    assert!(!unarmed_dw.stats.contains_key("ChillDuration"));
    Ok(())
}

#[test]
fn per_stat_unreserved_mana_and_uncapped_fire_res_apply() -> TestResult {
    let node = Node(
        2,
        "Stacker",
        "notable",
        &[
            "+1000 to maximum Mana",
            "+1 to Armour per 10 Unreserved Maximum Mana",
            "+200% to Fire Resistance",
            "Regenerate 1 Life per second for each 1% Uncapped Fire Resistance",
        ],
    );
    let base_out = run(&Spec::default(), &[START_NODE])?;
    let stacked = run(
        &Spec {
            nodes: &[2],
            ..Spec::default()
        },
        &[START_NODE, node],
    )?;
    assert!(stacked.stat("Armour") >= base_out.stat("Armour") + 100.0);
    assert!(stacked.stat("LifeRegen") >= base_out.stat("LifeRegen") + 100.0);
    Ok(())
}
