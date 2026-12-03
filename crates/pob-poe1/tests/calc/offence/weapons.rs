//! Weapons: dual wield, weapon range, movement penalty, and swap-independent weapon rules.

use pob_poe1::calc::calculate_build_with_constants;
use serde_json::json;

use crate::{Gear, Spec, TestResult, build_xml, constants, data, item, run, tree};

use crate::calc::fixtures::{START_NODE, SkillSpec, add_skill, check_near, test_attack_skill};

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
    Ok(calculate_build_with_constants(
        &build_xml(&spec)?,
        &tree(&[START_NODE])?,
        bundle,
        Some(&constants()?),
    )?)
}

/// The test data with a `Short Claw` base. `range` replaces the weapon range of the claw.
fn bundle_with_claw(
    range: Option<u32>,
    melee_single_target: bool,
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
    if melee_single_target {
        for skill in bundle_val["skills"].as_array_mut().ok_or("skills array")? {
            if skill["id"] == "TestStrike" {
                skill["skill_types"]
                    .as_array_mut()
                    .ok_or("skill_types")?
                    .push(json!("MeleeSingleTarget"));
            }
        }
    }
    Ok(serde_json::from_value(bundle_val)?)
}

/// Attack speed of a dual wielded `TestStrike` with a sword and a claw and the given mod lines.
fn dual_wield_speed(lines: &[&str]) -> Result<f64, Box<dyn std::error::Error>> {
    let bundle = bundle_with_claw(None, false)?;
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
            text: item("Heavy Plate", lines),
        },
    ];
    let out = calculate_with_skill(&bundle, &gear)?;
    Ok(out.stat("Speed"))
}

#[test]
fn off_hand_speed_needs_two_different_one_handed_weapon_types() -> TestResult {
    let plain = dual_wield_speed(&[])?;
    let boosted = dual_wield_speed(&[
        "30% increased Off Hand Attack Speed while wielding two different Weapon Types",
    ])?;
    assert!(boosted > plain, "{boosted} <= {plain}");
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
    let bundle = bundle_with_claw(Some(9), true)?;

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
        damage(&["100% increased Damage while Unencumbered"])?,
        plain * 2.0
    );
    Ok(())
}
