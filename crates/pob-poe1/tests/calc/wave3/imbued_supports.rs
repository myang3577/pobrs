//! Socket group `imbuedSupport`: a level 1 support added to the active skills of the group.

use crate::{Gear, Node, START, Spec, TestResult, item, run_with_constants};

const START_NODE: Node = Node(START, "Marauder", "class_start", &[]);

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
    let out = run_with_constants(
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
    Ok(run_with_constants(&spec, &[START_NODE])?.stat("PhysicalHitAverage"))
}

#[test]
fn imbued_support_applies_effect_and_mana_multiplier_to_an_aura() -> TestResult {
    let imbued = group(
        "slot=\"Weapon 1\" imbuedSupport=\"Generosity\"",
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
        "imbuedSupport=\"Generosity\"",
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
