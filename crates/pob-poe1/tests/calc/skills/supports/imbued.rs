//! Socket group `imbuedSupport`: a level 1 support added to the active skills of the group.

use crate::{Gear, Spec, TestResult, item, run};

use crate::calc::fixtures::START_NODE;

fn gem(name: &str) -> String {
    format!(
        "<Gem nameSpec=\"{name}\" skillId=\"{name}\" level=\"1\" quality=\"0\" enabled=\"true\" \
         count=\"1\"/>"
    )
}

/// A socket group with one gem. `attrs` are extra attributes of the `<Skill>` element.
fn group(attrs: &str, name: &str) -> String {
    format!("<Skill enabled=\"true\" {attrs}>{}</Skill>", gem(name))
}

fn sword() -> [Gear; 1] {
    [Gear {
        slot: "Weapon 1",
        text: item("Rusted Sword", &["Quality: 0"]),
    }]
}

type Res<T> = Result<T, Box<dyn std::error::Error>>;

fn aura(groups: &str) -> Res<(f64, f64)> {
    let out = run(
        &Spec {
            groups,
            ..Spec::default()
        },
        &[START_NODE],
    )?;
    Ok((out.stat("Armour"), out.stat("ManaReserved")))
}

fn hit(groups: &str) -> Res<f64> {
    let gear = sword();
    let spec = Spec {
        gear: &gear,
        groups,
        ..Spec::default()
    };
    Ok(run(&spec, &[START_NODE])?.stat("PhysicalHitAverage"))
}

#[test]
fn imbued_support_applies_effect_and_mana_multiplier_to_an_aura() -> TestResult {
    let imbued = group(
        "slot=\"Weapon 1\" imbuedSupport=\"TestAuraSupport\"",
        "Determination",
    );
    // 50 percent increased aura effect, and 50 percent x 1.3 reservation of 47 mana.
    assert_eq!(aura(&imbued)?, (150.0, 31.0));
    Ok(())
}

#[test]
fn missing_or_unusable_imbued_support_has_no_effect() -> TestResult {
    let baseline = (100.0, 24.0);
    // No attribute, an unknown name, an active skill name, and a group without a slot.
    for attrs in [
        "slot=\"Weapon 1\"",
        "slot=\"Weapon 1\" imbuedSupport=\"Nothing\"",
        "slot=\"Weapon 1\" imbuedSupport=\"Determination\"",
        "imbuedSupport=\"TestAuraSupport\"",
    ] {
        assert_eq!(aura(&group(attrs, "Determination"))?, baseline, "{attrs}");
    }
    Ok(())
}

#[test]
fn imbued_support_modifies_the_main_skill() -> TestResult {
    let plain = hit(&group("slot=\"Weapon 1\"", "TestStrike"))?;
    let imbued = hit(&group(
        "slot=\"Weapon 1\" imbuedSupport=\"Brutality\"",
        "TestStrike",
    ))?;
    // 30 percent more damage.
    assert_eq!(imbued, (plain * 1.3).round());
    let none = hit(&group("slot=\"Weapon 1\" imbuedSupport=\"\"", "TestStrike"))?;
    assert_eq!(none, plain);
    Ok(())
}

fn gem_at(name: &str, level: u32) -> String {
    format!(
        "<Gem nameSpec=\"{name}\" skillId=\"{name}\" level=\"{level}\" quality=\"0\" \
         enabled=\"true\" count=\"1\"/>"
    )
}

/// A socket group with `Determination` and the given supports.
fn linked(attrs: &str, supports: &[(&str, u32)]) -> String {
    let gems: String = supports.iter().map(|&(n, l)| gem_at(n, l)).collect();
    format!(
        "<Skill enabled=\"true\" {attrs}>{}{gems}</Skill>",
        gem("Determination")
    )
}

const SLOT: &str = "slot=\"Weapon 1\"";

#[test]
fn imbued_name_lookup_ignores_case_and_support_suffix() -> TestResult {
    for name in [
        "testaurasupport",
        "TestAuraSupport Support",
        "TESTAURASUPPORT support",
    ] {
        let attrs = format!("{SLOT} imbuedSupport=\"{name}\"");
        assert_eq!(
            aura(&group(&attrs, "Determination"))?,
            (150.0, 31.0),
            "{name}"
        );
    }
    Ok(())
}

#[test]
fn socketed_support_and_imbued_copy_apply_once() -> TestResult {
    let attrs = format!("{SLOT} imbuedSupport=\"TestAuraSupport\"");
    let once = aura(&linked(SLOT, &[("TestAuraSupport", 2)]))?;
    assert_eq!(once.0, 150.0);
    // The level 2 socketed gem supersedes the level 1 imbued gem. It does not stack.
    assert_eq!(aura(&linked(&attrs, &[("TestAuraSupport", 2)]))?, once);
    Ok(())
}

#[test]
fn awakened_support_replaces_the_imbued_base_support() -> TestResult {
    let attrs = format!("{SLOT} imbuedSupport=\"TestAuraSupport\"");
    let awakened = [("AwakenedTestAuraSupport", 1)];
    let socketed = aura(&linked(SLOT, &awakened))?;
    assert_eq!(socketed.0, 180.0);
    assert_eq!(aura(&linked(&attrs, &awakened))?, socketed);
    // An imbued Awakened support also supersedes a socketed base support.
    let attrs = format!("{SLOT} imbuedSupport=\"AwakenedTestAuraSupport\"");
    assert_eq!(aura(&linked(&attrs, &[("TestAuraSupport", 1)]))?, socketed);
    Ok(())
}

#[test]
fn imbued_support_of_a_slot_comes_from_its_last_group() -> TestResult {
    let first = group(
        &format!("{SLOT} imbuedSupport=\"TestAuraSupport\""),
        "Determination",
    );
    let last = group(
        &format!("{SLOT} imbuedSupport=\"AwakenedTestAuraSupport\""),
        "TestStrike",
    );
    // Both groups use the imbued support of the last group of the slot.
    assert_eq!(aura(&format!("{first}{last}"))?.0, 180.0);
    // A last group without a valid support does not replace it.
    let invalid = group(&format!("{SLOT} imbuedSupport=\"Nothing\""), "TestStrike");
    assert_eq!(aura(&format!("{first}{invalid}"))?.0, 150.0);
    Ok(())
}

#[test]
fn extra_support_of_an_item_skips_item_granted_groups() -> TestResult {
    let run = |granted: &str, groups: &str| -> Res<f64> {
        let support = "Socketed Gems are Supported by Level 1 TestAuraSupport";
        let gear = [Gear {
            slot: "Weapon 1",
            text: item("Rusted Sword", &[support, granted]),
        }];
        let spec = Spec {
            gear: &gear,
            groups,
            ..Spec::default()
        };
        Ok(run(&spec, &[START_NODE])?.stat("Armour"))
    };
    assert_eq!(run("", &group(SLOT, "Determination"))?, 150.0);
    let granted = "Grants Level 1 Determination";
    assert_eq!(run(granted, "")?, 100.0);
    // Other gems in the item do not change that.
    assert_eq!(run(granted, &group(SLOT, "TestStrike"))?, 100.0);
    Ok(())
}
