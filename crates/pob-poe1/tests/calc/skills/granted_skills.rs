//! Skills that items and passives grant without a socket group in the build.

use crate::calc::fixtures::{START_NODE, SkillSpec, add_skill, eval_bundle};
use crate::{Gear, Node, Spec, TestResult, data, item, run};

type Res<T> = Result<T, Box<dyn std::error::Error>>;

/// A socket group of Determination that the Plate Vest grants.
const SAVED_GROUP: &str = "<Skill enabled=\"true\" slot=\"Body Armour\" \
    source=\"Item:1:Test Item, Plate Vest\"><Gem nameSpec=\"Determination\" \
    skillId=\"Determination\" level=\"1\" quality=\"0\" enabled=\"true\" count=\"1\"/></Skill>";

/// Armour of Determination with `lines` on a Plate Vest of 100 armour, and the reserved mana.
fn aura(lines: &[&str], groups: &str) -> Res<(f64, f64)> {
    let gear = [Gear {
        slot: "Body Armour",
        text: item("Plate Vest", lines),
    }];
    let spec = Spec {
        gear: &gear,
        groups,
        ..Spec::default()
    };
    let out = run(&spec, &[START_NODE])?;
    Ok((out.stat("Armour") - 100.0, out.stat("ManaReserved")))
}

#[test]
fn an_item_grants_a_skill_that_reserves_mana() -> TestResult {
    assert_eq!(aura(&["Grants Level 2 Determination"], "")?, (120.0, 24.0));
    assert_eq!(aura(&[], "")?, (0.0, 0.0));
    Ok(())
}

#[test]
fn two_equal_grants_of_an_item_share_one_group() -> TestResult {
    // Upstream gives the second grant the group of the first (`CalcSetup.lua:1525-1530`).
    let granted = [
        "Grants Level 2 Determination",
        "Grants Level 2 Determination",
    ];
    assert_eq!(aura(&granted, "")?, (120.0, 24.0));
    assert_eq!(aura(&granted, SAVED_GROUP)?, (120.0, 24.0));
    Ok(())
}

#[test]
fn a_disabled_item_still_grants_its_skills() -> TestResult {
    // Upstream collects the granted skills before it removes the disabled items
    // (`CalcSetup.lua:838, 997`): the vest gives no armour, but Determination gives 120.
    let gear = [
        Gear {
            slot: "Weapon 1",
            text: item("Rusted Sword", &["Can't use Chest armour"]),
        },
        Gear {
            slot: "Body Armour",
            text: item("Plate Vest", &["Grants Level 2 Determination"]),
        },
    ];
    let spec = Spec {
        gear: &gear,
        ..Spec::default()
    };
    let out = run(&spec, &[START_NODE])?;
    assert_eq!(
        (out.stat("Armour"), out.stat("ManaReserved")),
        (120.0, 24.0)
    );
    Ok(())
}

#[test]
fn a_saved_group_of_a_granted_skill_counts_once_at_the_level_of_the_item() -> TestResult {
    let granted = ["Grants Level 2 Determination"];
    assert_eq!(aura(&granted, SAVED_GROUP)?, (120.0, 24.0));
    Ok(())
}

#[test]
fn a_saved_group_of_a_skill_that_no_item_grants_has_no_effect() -> TestResult {
    assert_eq!(aura(&[], SAVED_GROUP)?, (0.0, 0.0));
    Ok(())
}

#[test]
fn granted_skills_are_not_socketed_gems() -> TestResult {
    let lines = [
        "Grants Level 1 Determination",
        "+1 to Level of Socketed Gems",
    ];
    assert_eq!(aura(&lines, "")?.0, 100.0);
    let socketed = SAVED_GROUP.replace("source=\"Item:1:Test Item, Plate Vest\"", "");
    assert_eq!(aura(&lines[1..], &socketed)?.0, 120.0);
    Ok(())
}

#[test]
fn a_passive_grants_a_skill() -> TestResult {
    let node = Node(2, "Aura", "notable", &["Grants Level 2 Determination"]);
    let spec = Spec {
        nodes: &[2],
        ..Spec::default()
    };
    assert_eq!(run(&spec, &[START_NODE, node])?.stat("Armour"), 120.0);
    Ok(())
}

#[test]
fn a_line_can_name_a_support_with_or_without_the_word_support() -> TestResult {
    let gem = SAVED_GROUP.replace("source=\"Item:1:Test Item, Plate Vest\"", "");
    for name in ["TestAuraSupport", "TestAuraSupport Support"] {
        let line = format!("Socketed Gems are Supported by Level 1 {name}");
        assert_eq!(aura(&[&line], &gem)?.0, 150.0, "{name}");
    }
    Ok(())
}

#[test]
fn a_skill_gem_has_priority_over_a_skill_with_the_same_name() -> TestResult {
    let mut bundle = data()?;
    for (id, armour) in [("GuardAura", 10.0), ("ZombieAura", 20.0)] {
        let skill = SkillSpec {
            types: &["Spell", "Buff"],
            tags: serde_json::json!([{"type": "GlobalEffect", "effectType": "Buff"}]),
            ..SkillSpec::spell(id, "guard_armour", [armour, armour], "Armour")
        };
        add_skill(&mut bundle, &skill)?;
        for skill in bundle.skills.iter_mut().filter(|skill| skill.id == id) {
            "Guarding".clone_into(&mut skill.name);
        }
    }
    bundle
        .gems
        .retain(|gem| gem.granted_effect_id != "ZombieAura");
    let gear = [Gear {
        slot: "Body Armour",
        text: item("Plate Vest", &["Grants Level 1 Guarding"]),
    }];
    let spec = Spec {
        gear: &gear,
        ..Spec::default()
    };
    let out = eval_bundle(&spec, &[START_NODE], &bundle)?;
    assert_eq!(out.stat("Armour"), 110.0);
    Ok(())
}
