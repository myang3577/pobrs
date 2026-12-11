//! Weapons: dual wield, weapon range, movement penalty, and swap-independent weapon rules.

use pob_poe1::calc::calculate_build;
use serde_json::json;

use crate::{Gear, Spec, TestResult, build_xml, constants, data, item, run, tree};

use crate::calc::fixtures::{
    START_NODE, SkillSpec, add_skill, assert_close, bundle_with_types, check_near, eval_bundle,
    test_attack_skill,
};

#[test]
fn damage_in_one_hand_is_local_to_the_weapon_in_that_hand() -> TestResult {
    let average = |lines: &[&str]| -> Result<f64, Box<dyn std::error::Error>> {
        let gear = [Gear {
            slot: "Weapon 1",
            text: item("Rusted Sword", lines),
        }];
        let spec = Spec {
            gear: &gear,
            skill: true,
            ..Spec::default()
        };
        Ok(run(&spec, &[START_NODE])?.stat("AverageDamage"))
    };
    let increased = "100% increased Physical Damage";
    let local = average(&["Adds 100 to 100 Physical Damage", increased])?;
    let main_hand = average(&["Adds 100 to 100 Physical Damage in Main Hand", increased])?;
    assert_eq!(main_hand, local);
    let off_hand = average(&["Adds 100 to 100 Physical Damage in Off Hand", increased])?;
    assert_eq!(off_hand, average(&[increased])?);
    Ok(())
}

#[test]
fn dual_wield_burst_damage_uses_the_off_hand_average() -> TestResult {
    let sword = |slot, damage: &str| Gear {
        slot,
        text: item("Rusted Sword", &["Quality: 0", damage]),
    };
    let nodes = [
        START_NODE,
        crate::Node(
            2,
            "Hits",
            "notable",
            &["Hits can't be Evaded", "Never deal Critical Strikes"],
        ),
    ];
    let average = |gear: &[Gear]| {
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
    let off_damage = "Adds 100 to 100 Physical Damage";
    let single = average(&[sword("Weapon 1", off_damage)])?;
    let dual = average(&[
        sword("Weapon 1", "Quality: 0"),
        sword("Weapon 2", off_damage),
    ])?;
    assert_eq!(dual.stat("AverageBurstHits"), 1.0);
    assert_eq!(
        dual.stat("AverageBurstDamage"),
        single.stat("AverageDamage")
    );
    assert!(dual.stat("AverageDamage") < dual.stat("AverageBurstDamage"));
    Ok(())
}

#[test]
fn bow_mastery_converts_projectile_speed_to_bow_hit_damage() -> TestResult {
    let mut bundle = bundle_with_types(&["Projectile", "RangedAttack"])?;
    let shot = bundle
        .skills
        .iter_mut()
        .find(|s| s.id == "TestStrike")
        .ok_or("missing attack")?;
    shot.skill_types.retain(|kind| kind != "Melee");
    let mut bow = bundle
        .bases
        .iter()
        .find(|b| b.name == "Rusted Sword")
        .cloned()
        .ok_or("missing weapon base")?;
    "Short Bow".clone_into(&mut bow.name);
    "Bow".clone_into(&mut bow.item_type);
    bundle.bases.push(bow);
    let run_with = |weapon, enabled| {
        let nodes = [
            START_NODE,
            crate::Node(
                2,
                "Projectiles",
                "notable",
                &[
                    "50% increased Projectile Speed",
                    "Skills fire 2 additional Projectiles",
                    "Skills Chain +1 times",
                    "Projectile Attack Skills have 50% increased Critical Strike Chance",
                ],
            ),
            crate::Node(
                3,
                "Bow Mastery",
                "notable",
                &["Increases and Reductions to Projectile Speed also apply to Damage with Bows"],
            ),
        ];
        let gear = [Gear {
            slot: "Weapon 1",
            text: item(weapon, &["Quality: 0"]),
        }];
        eval_bundle(
            &Spec {
                gear: &gear,
                skill: true,
                nodes: if enabled { &[2, 3] } else { &[2] },
                ..Spec::default()
            },
            &nodes,
            &bundle,
        )
    };
    let plain = run_with("Short Bow", false)?;
    let bow = run_with("Short Bow", true)?;
    assert_eq!(bow.stat("ProjectileCount"), 3.0);
    assert_eq!(bow.stat("ChainMax"), 1.0);
    assert_close(bow.stat("CritChance"), 7.5);
    assert_close(bow.stat("AverageHit") / plain.stat("AverageHit"), 1.5);
    let sword = run_with("Rusted Sword", true)?;
    assert_eq!(
        sword.stat("AverageHit"),
        run_with("Rusted Sword", false)?.stat("AverageHit")
    );
    Ok(())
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

fn body(base: &str, lines: &[&str]) -> [Gear; 1] {
    [Gear {
        slot: "Body Armour",
        text: item(base, lines),
    }]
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

#[test]
fn dual_wield_only_requires_real_main_hand_weapon() -> TestResult {
    let mut bundle = data()?;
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
    let consts = constants()?;
    let group = "<Skill enabled=\"true\" mainActiveSkill=\"1\" slot=\"\">\
                 <Gem nameSpec=\"Dual Strike\" level=\"1\" quality=\"0\" enabled=\"true\" count=\"1\"/>\
                 </Skill>";
    let off_only = [Gear {
        slot: "Weapon 2",
        text: item("Rusted Sword", &["Quality: 0", "Physical Damage: 10"]),
    }];
    let unarmed_dw = crate::calc::fixtures::eval_main(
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
    let dual_wielding = crate::calc::fixtures::eval_main(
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

fn calculate_with_skill(
    bundle: &pob_data_gen::game_data::GameDataBundle,
    gear: &[Gear],
) -> Result<pob_poe1::calc::Poe1CalcOutput, Box<dyn std::error::Error>> {
    let spec = Spec {
        gear,
        skill: true,
        ..Spec::default()
    };
    Ok(calculate_build(
        &build_xml(&spec)?,
        &tree(&[START_NODE])?,
        bundle,
        &constants()?,
    )?)
}

/// The test data with a `Short Claw` base. `range` replaces the weapon range of the claw.
fn bundle_with_claw(
    range: Option<u32>,
    extra_types: &[&str],
) -> Result<pob_data_gen::game_data::GameDataBundle, Box<dyn std::error::Error>> {
    let mut bundle_val = serde_json::to_value(data()?)?;
    let mut claw = bundle_val["bases"][5].clone();
    claw["name"] = json!("Short Claw");
    claw["item_type"] = json!("Claw");
    if let Some(range) = range {
        claw["weapon"]["range"] = json!(range);
    }
    bundle_val["bases"]
        .as_array_mut()
        .ok_or("bases array")?
        .push(claw);
    for skill in bundle_val["skills"].as_array_mut().ok_or("skills array")? {
        if skill["id"] == "TestStrike" {
            let types = skill["skill_types"].as_array_mut().ok_or("skill_types")?;
            types.extend(extra_types.iter().map(|name| json!(name)));
        }
    }
    Ok(serde_json::from_value(bundle_val)?)
}

/// Attack speed of a dual wielded `TestStrike` with a sword and a claw and the given mod lines.
fn dual_wield_speed(lines: &[&str]) -> Result<f64, Box<dyn std::error::Error>> {
    dual_wield_speed_with(&bundle_with_claw(None, &[])?, lines)
}

fn dual_wield_speed_with(
    bundle: &pob_data_gen::game_data::GameDataBundle,
    lines: &[&str],
) -> Result<f64, Box<dyn std::error::Error>> {
    weapon_pair_speed(bundle, "Short Claw", lines)
}

/// Attack speed of `TestStrike` with a sword in the main hand and `off_hand` in the off hand.
fn weapon_pair_speed(
    bundle: &pob_data_gen::game_data::GameDataBundle,
    off_hand: &str,
    lines: &[&str],
) -> Result<f64, Box<dyn std::error::Error>> {
    let gear = [
        Gear {
            slot: "Weapon 1",
            text: item("Rusted Sword", &[]),
        },
        Gear {
            slot: "Weapon 2",
            text: item(off_hand, &[]),
        },
        Gear {
            slot: "Body Armour",
            text: item("Heavy Plate", lines),
        },
    ];
    Ok(calculate_with_skill(bundle, &gear)?.stat("Speed"))
}

#[test]
fn off_hand_speed_needs_two_different_one_handed_weapon_types() -> TestResult {
    let plain = dual_wield_speed(&[])?;
    let boosted = dual_wield_speed(&[
        "30% increased Off Hand Attack Speed while wielding two different Weapon Types",
    ])?;
    assert!(boosted > plain, "{boosted} <= {plain}");
    // Two swords share one weapon type, so the condition does not hold.
    let bundle = bundle_with_claw(None, &[])?;
    let boost = ["30% increased Off Hand Attack Speed while wielding two different Weapon Types"];
    check_near(
        weapon_pair_speed(&bundle, "Rusted Sword", &boost)?,
        weapon_pair_speed(&bundle, "Rusted Sword", &[])?,
    );
    Ok(())
}

/// The test data where `TestStrike` has a fixed stat that maps to the modifier `name`.
fn bundle_with_skill_stat(
    name: &str,
    mod_type: &str,
    value: &serde_json::Value,
) -> Result<pob_data_gen::game_data::GameDataBundle, Box<dyn std::error::Error>> {
    let mut value_json = serde_json::to_value(bundle_with_claw(None, &[])?)?;
    for skill in value_json["skills"].as_array_mut().ok_or("skills array")? {
        if skill["id"] == "TestStrike" {
            let level = |n: u32| json!({"level": n, "actor_level": null, "stat_interpolation": [1], "values": [1.0]});
            let set = &mut skill["stat_sets"][0];
            set["stat_keys"] = json!(["fixed_stat"]);
            set["levels"] = json!([level(1), level(2)]);
            set["stat_map"]["fixed_stat"] = serde_json::to_value(
                crate::calc::fixtures::mapping_entry(name, mod_type, value, 0, &json!([]))?,
            )?;
        }
    }
    Ok(serde_json::from_value(value_json)?)
}

#[test]
fn off_hand_attack_speed_flag_replaces_the_combined_speed() -> TestResult {
    let bundle = bundle_with_skill_stat("UseOffhandAttackSpeed", "FLAG", &json!(true))?;
    let faster_off_hand =
        ["30% increased Off Hand Attack Speed while wielding two different Weapon Types"];
    let plain = dual_wield_speed(&[])?;
    let combined = dual_wield_speed(&faster_off_hand)?;
    let off_hand_only = dual_wield_speed_with(&bundle, &faster_off_hand)?;
    assert!(combined < off_hand_only, "{combined} >= {off_hand_only}");
    check_near(off_hand_only / plain, 1.3);
    Ok(())
}

#[test]
fn totems_and_traps_skip_the_action_speed_of_the_player() -> TestResult {
    let hasted = ["10% increased Action Speed"];
    for skill_type in ["SummonsTotem", "Trapped"] {
        let bundle = bundle_with_claw(None, &[skill_type])?;
        let plain = dual_wield_speed_with(&bundle, &[])?;
        let ratio = dual_wield_speed_with(&bundle, &hasted)? / plain;
        assert!((ratio - 1.0).abs() < 1e-6, "{skill_type}: {ratio}");
    }
    Ok(())
}

#[test]
fn action_speed_scales_the_speed_of_self_cast_attacks() -> TestResult {
    let plain = dual_wield_speed(&[])?;
    let hasted = dual_wield_speed(&["10% increased Action Speed"])?;
    check_near(hasted / plain, 1.1);
    Ok(())
}

#[test]
fn weapon_range_takes_minimum_across_dual_wielded_hands() -> TestResult {
    // A MeleeSingleTarget skill and a shorter off-hand weapon (range 9 vs Rusted Sword 11).
    let bundle = bundle_with_claw(Some(9), &["MeleeSingleTarget"])?;

    let gear = [
        Gear {
            slot: "Weapon 1",
            text: item("Rusted Sword", &[]),
        },
        Gear {
            slot: "Weapon 2",
            text: item("Short Claw", &[]),
        },
    ];
    let out = calculate_with_skill(&bundle, &gear)?;
    // min(100, 11, 9) + 2 = 11.
    check_near(out.stat("WeaponRange"), 11.0);
    check_near(out.stat("WeaponRangeMetre"), 1.1);
    Ok(())
}

/// A buff skill that sets `DisableWeapons`, as Manifested Dancing Dervishes do.
fn weapon_disabler_bundle()
-> Result<pob_data_gen::game_data::GameDataBundle, Box<dyn std::error::Error>> {
    let mut bundle = data()?;
    add_skill(
        &mut bundle,
        &SkillSpec {
            id: "WeaponDisabler",
            is_support: false,
            types: &["Buff", "Spell"],
            req: &[],
            add: &[],
            excl: &[],
            stat_key: "disable_weapons_stat",
            vals: [1.0, 1.0],
            mod_name: "DisableWeapons",
            mod_type: "FLAG",
            mod_val: json!(true),
            kw_flags: 0,
            tags: json!([{"type": "GlobalEffect", "effectType": "Buff"}]),
        },
    )?;
    Ok(bundle)
}

#[test]
fn disable_weapons_buff_switches_attacks_to_the_unarmed_base() -> TestResult {
    let bundle = weapon_disabler_bundle()?;
    let consts = constants()?;
    let gear = [Gear {
        slot: "Weapon 1",
        text: item("Rusted Sword", &["Quality: 0", "Physical Damage: 15"]),
    }];
    let disabler = "<Skill enabled=\"true\" slot=\"\"><Gem nameSpec=\"WeaponDisabler\" \
                    level=\"1\" quality=\"0\" enabled=\"true\" count=\"1\"/></Skill>";
    let eval = |groups: &str| {
        crate::calc::fixtures::eval_main(
            &bundle,
            &consts,
            &Spec {
                gear: &gear,
                skill: true,
                groups,
                ..Spec::default()
            },
            &[START_NODE],
        )
    };
    let armed = eval("")?;
    assert_eq!(armed.stat("PreEffectiveCritChance"), 5.0);
    // Unarmed attacks have no base critical strike chance and the class unarmed attack rate.
    let unarmed = eval(disabler)?;
    assert_eq!(unarmed.stat("PreEffectiveCritChance"), 0.0);
    assert_eq!(unarmed.stat("Speed"), 1.2);
    Ok(())
}

#[test]
fn disable_weapons_buff_sets_unarmed_and_unencumbered_conditions() -> TestResult {
    let bundle = weapon_disabler_bundle()?;
    let consts = constants()?;
    let disabler = "<Skill enabled=\"true\" slot=\"\"><Gem nameSpec=\"WeaponDisabler\" \
                    level=\"1\" quality=\"0\" enabled=\"true\" count=\"1\"/></Skill>";
    let damage = |lines: &'static [&'static str]| {
        let node = crate::Node(2, "Bare", "notable", lines);
        crate::calc::fixtures::eval_main(
            &bundle,
            &consts,
            &Spec {
                skill: true,
                groups: disabler,
                nodes: &[2],
                ..Spec::default()
            },
            &[START_NODE, node],
        )
        .map(|out| out.stat("AverageDamage"))
    };
    let plain = damage(&[])?;
    assert_eq!(
        damage(&["100% increased Damage while Unarmed"])?,
        plain * 2.0
    );
    assert_eq!(
        damage(&["100% increased Damage while you are Unencumbered"])?,
        plain * 2.0
    );
    Ok(())
}

#[test]
fn leech_of_both_weapons_adds_up_when_the_skill_hits_with_both_at_once() -> TestResult {
    let gear = [
        Gear {
            slot: "Weapon 1",
            text: item("Rusted Sword", &[]),
        },
        Gear {
            slot: "Weapon 2",
            text: item("Short Claw", &[]),
        },
        Gear {
            slot: "Body Armour",
            text: item("Heavy Plate", &["Life Leech from Melee Damage is Instant"]),
        },
    ];
    let single = calculate_with_skill(&bundle_with_claw(None, &[])?, &gear)?;
    let both = bundle_with_skill_stat(
        "SkillData",
        "LIST",
        &json!({"key": "doubleHitsWhenDualWielding", "value": true}),
    )?;
    let double = calculate_with_skill(&both, &gear)?;
    // Each hand leeches all of its life instantly. The hands average, or add up when both hit.
    check_near(single.stat("LifeLeechInstantProportion"), 1.0);
    check_near(double.stat("LifeLeechInstantProportion"), 2.0);
    Ok(())
}
