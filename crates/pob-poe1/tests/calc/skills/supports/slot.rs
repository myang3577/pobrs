//! Supports of the other groups in the slot of an item-granted skill, and the totem limit.

use pob_data_gen::game_data::{GameDataBundle, SupportedSkills};
use serde_json::Value;

use crate::{Gear, Spec, TestResult, data, item, run};

use crate::calc::fixtures::{
    START_NODE, SkillSpec, add_skill, eval_bundle, eval_groups, spell_group,
};

type Res<T> = Result<T, Box<dyn std::error::Error>>;

fn group(attrs: &str, name: &str) -> String {
    format!(
        "<Skill enabled=\"true\" {attrs}><Gem nameSpec=\"{name}\" skillId=\"{name}\" level=\"1\" \
         quality=\"0\" enabled=\"true\" count=\"1\"/></Skill>"
    )
}

/// Armour with `lines` on the weapon.
fn armour(lines: &[&str], groups: &str) -> Res<f64> {
    armour_in(&data()?, lines, groups)
}

/// Armour with `lines` on the weapon and the game data `bundle`.
fn armour_in(bundle: &GameDataBundle, lines: &[&str], groups: &str) -> Res<f64> {
    let gear = [Gear {
        slot: "Weapon 1",
        text: item("Rusted Sword", lines),
    }];
    let spec = Spec {
        gear: &gear,
        groups,
        ..Spec::default()
    };
    Ok(eval_bundle(&spec, &[START_NODE], bundle)?.stat("Armour"))
}

#[test]
fn item_granted_skill_takes_supports_of_other_groups_in_its_slot() -> TestResult {
    let slot = "slot=\"Weapon 1\"";
    let granted = ["Grants Level 1 Determination"];
    let support = group(slot, "TestAuraSupport");
    assert_eq!(armour(&granted, "")?, 100.0);
    assert_eq!(armour(&granted, &support)?, 150.0);
    // A support in another slot does not link.
    let other = group("slot=\"Helmet\"", "TestAuraSupport");
    assert_eq!(armour(&granted, &other)?, 100.0);
    // A skill gem group, not granted by an item, only uses its own supports.
    let own = group(slot, "Determination");
    assert_eq!(armour(&[], &format!("{own}{support}"))?, 100.0);
    Ok(())
}

#[test]
fn a_support_of_gems_does_not_support_a_granted_skill() -> TestResult {
    let mut bundle = data()?;
    let mut supports = bundle.skills.iter_mut();
    let support = supports.find(|skill| skill.id == "TestAuraSupport");
    support.ok_or("no support")?.supported_skills = SupportedSkills::Gems;
    let slot = "slot=\"Weapon 1\"";
    let support = group(slot, "TestAuraSupport");
    let granted = ["Grants Level 1 Determination"];
    assert_eq!(armour_in(&bundle, &granted, &support)?, 100.0);
    let gems = support.replace(
        "<Gem ",
        "<Gem nameSpec=\"Determination\" \
        skillId=\"Determination\" level=\"1\" quality=\"0\" enabled=\"true\" count=\"1\"/><Gem ",
    );
    assert_eq!(armour_in(&bundle, &[], &gems)?, 150.0);
    let item_support = "Socketed Gems are Supported by Level 1 TestAuraSupport";
    assert_eq!(
        armour_in(&bundle, &[item_support], &group(slot, "Determination"))?,
        150.0
    );
    Ok(())
}

#[test]
fn no_supports_item_granted_skill_skips_slot_and_own_supports() -> TestResult {
    let slot = "slot=\"Body Armour\"";
    let granted = format!(
        "<Skill enabled=\"true\" {slot} source=\"Item:1:Curse Plate, Plate Vest\">\
         <Gem nameSpec=\"Determination\" skillId=\"Determination\" level=\"1\" quality=\"0\" enabled=\"true\" count=\"1\"/>\
         <Gem nameSpec=\"TestAuraSupport\" skillId=\"TestAuraSupport\" level=\"1\" quality=\"0\" enabled=\"true\" count=\"1\"/>\
         </Skill>"
    );
    let support = group(slot, "TestAuraSupport");
    let groups = format!("{granted}{support}");
    let gear = [Gear {
        slot: "Body Armour",
        text: "Rarity: RARE\nCurse Plate\nPlate Vest\nCurse Enemies with Determination on Hit"
            .to_owned(),
    }];
    let out = run(
        &Spec {
            gear: &gear,
            groups: &groups,
            ..Spec::default()
        },
        &[START_NODE],
    )?;
    // Plate Vest (100) + un-supported Determination (100) = 200 (not 250 with TestAuraSupport).
    assert_eq!(out.stat("Armour"), 200.0);
    let trigger_gear = [Gear {
        slot: "Body Armour",
        text: "Rarity: RARE\nCurse Plate\nPlate Vest\nTrigger Level 1 Determination on Hit"
            .to_owned(),
    }];
    let supported = run(
        &Spec {
            gear: &trigger_gear,
            groups: &groups,
            ..Spec::default()
        },
        &[START_NODE],
    )?;
    assert_eq!(supported.stat("Armour"), 250.0);
    Ok(())
}

#[test]
fn totem_skill_outputs_the_totem_limit_of_the_main_skill() -> TestResult {
    let mut bundle = data()?;
    let totem = SkillSpec {
        id: "TestTotem",
        is_support: false,
        types: &["Spell", "SummonsTotem"],
        req: &[],
        add: &[],
        excl: &[],
        stat_key: "test_totem_limit",
        vals: [2.0, 2.0],
        mod_name: "ActiveTotemLimit",
        mod_type: "BASE",
        mod_val: Value::Null,
        kw_flags: 0,
        tags: serde_json::json!([]),
    };
    add_skill(&mut bundle, &totem)?;
    let out = eval_groups(&spell_group("TestTotem", 1), &bundle)?;
    assert_eq!(out.stat("ActiveTotemLimit"), 3.0);
    assert_eq!(out.stat("TotemsSummoned"), 3.0);
    Ok(())
}

#[test]
fn an_item_links_its_supports_to_the_skills_of_another_slot() -> TestResult {
    let line = ["Socketed Support Gems can also Support Skills from your Body Armour"];
    let support = group("slot=\"Weapon 1\"", "TestAuraSupport");
    let groups = format!(
        "{}{support}",
        group("slot=\"Body Armour\"", "Determination")
    );
    assert_eq!(armour(&[], &groups)?, 100.0);
    assert_eq!(armour(&line, &groups)?, 150.0);
    // The supports of the target slot do not support the skills of the item.
    let reverse = format!(
        "{}{}",
        group("slot=\"Weapon 1\"", "Determination"),
        group("slot=\"Body Armour\"", "TestAuraSupport")
    );
    assert_eq!(armour(&line, &reverse)?, 100.0);
    Ok(())
}
