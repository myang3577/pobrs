//! Skills that disable the weapons of the character (`DisableWeapons`).

use serde_json::json;

use crate::{Gear, Node, Spec, TestResult, constants, data, item};

use crate::calc::fixtures::{START_NODE, SkillSpec, add_skill, eval_main};

/// A group of the skill of [`add_weapon_disabler`].
pub(in crate::calc) const DISABLER_GROUP: &str = "<Skill enabled=\"true\" slot=\"\"><Gem \
    nameSpec=\"WeaponDisabler\" level=\"1\" quality=\"0\" enabled=\"true\" count=\"1\"/></Skill>";

fn weapon_disabler_bundle()
-> Result<pob_data_gen::game_data::GameDataBundle, Box<dyn std::error::Error>> {
    let mut bundle = data()?;
    add_weapon_disabler(&mut bundle)?;
    Ok(bundle)
}

/// Adds a buff skill that sets `DisableWeapons`, as Manifested Dancing Dervishes do.
pub(in crate::calc) fn add_weapon_disabler(
    bundle: &mut pob_data_gen::game_data::GameDataBundle,
) -> TestResult {
    add_skill(
        bundle,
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
    Ok(())
}

#[test]
fn disable_weapons_buff_switches_attacks_to_the_unarmed_base() -> TestResult {
    let mut bundle = weapon_disabler_bundle()?;
    // The weapon still decides which skills are usable.
    for skill in bundle.skills.iter_mut().filter(|s| s.id == "TestStrike") {
        skill.weapon_types = vec!["One Handed Sword".to_owned()];
    }
    let consts = constants()?;
    let gear = [Gear {
        slot: "Weapon 1",
        text: item("Rusted Sword", &["Quality: 0", "Physical Damage: 15"]),
    }];
    let disabler = "<Skill enabled=\"true\" slot=\"\"><Gem nameSpec=\"WeaponDisabler\" \
                    level=\"1\" quality=\"0\" enabled=\"true\" count=\"1\"/></Skill>";
    let eval = |groups: &str| {
        eval_main(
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
    // The unarmed attack takes 833 ms (the client `Characters` table).
    assert!((unarmed.stat("Speed") - 1000.0 / 833.0).abs() < 1e-9);
    Ok(())
}

#[test]
fn disable_weapons_buff_sets_unarmed_and_unencumbered_conditions() -> TestResult {
    let bundle = weapon_disabler_bundle()?;
    let consts = constants()?;
    let disabler = "<Skill enabled=\"true\" slot=\"\"><Gem nameSpec=\"WeaponDisabler\" \
                    level=\"1\" quality=\"0\" enabled=\"true\" count=\"1\"/></Skill>";
    let damage = |lines: &'static [&'static str]| {
        let node = Node(2, "Bare", "notable", lines);
        eval_main(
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
fn an_unarmed_attack_keeps_the_flags_of_the_wielded_weapon() -> TestResult {
    let bundle = weapon_disabler_bundle()?;
    let consts = constants()?;
    let gear = [Gear {
        slot: "Weapon 1",
        text: item("Rusted Sword", &["Quality: 0"]),
    }];
    let disabler = "<Skill enabled=\"true\" slot=\"\"><Gem nameSpec=\"WeaponDisabler\" \
                    level=\"1\" quality=\"0\" enabled=\"true\" count=\"1\"/></Skill>";
    let node = Node(
        2,
        "Swords",
        "notable",
        &["100% increased Attack Speed with Swords"],
    );
    let out = eval_main(
        &bundle,
        &consts,
        &Spec {
            gear: &gear,
            skill: true,
            groups: disabler,
            nodes: &[2],
            ..Spec::default()
        },
        &[START_NODE, node],
    )?;
    // Upstream sets the flags of the skill before the unarmed attack replaces the weapon
    // (`CalcPerform.lua:3585`). The unarmed attack takes 833 ms.
    assert!((out.stat("Speed") - 2.0 * 1000.0 / 833.0).abs() < 1e-9);
    Ok(())
}
