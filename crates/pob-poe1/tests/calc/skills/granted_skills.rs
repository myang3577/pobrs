//! Skills that items and passives grant, and their socket groups in the build.

use pob_core::build_xml::BuildDocument;
use pob_poe1::calc::{Poe1GameData, with_granted_groups};

use crate::calc::fixtures::{START_NODE, SkillSpec, add_skill, eval_bundle};
use crate::{Gear, Node, Spec, TestResult, data, item, run};

type Res<T> = Result<T, Box<dyn std::error::Error>>;

/// A socket group of Determination that the Plate Vest grants.
const SAVED_GROUP: &str = "<Skill enabled=\"true\" slot=\"Body Armour\" \
    source=\"Item:1:Test Item, Plate Vest\"><Gem nameSpec=\"Determination\" \
    skillId=\"Determination\" level=\"1\" quality=\"0\" enabled=\"true\" count=\"1\"/></Skill>";

/// Armor of Determination with `lines` on a Plate Vest of 100 armor, and the reserved mana.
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
    // (`CalcSetup.lua:838, 997`): the vest gives no armor, but Determination gives 120.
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
    for (id, armor) in [("GuardAura", 10.0), ("ZombieAura", 20.0)] {
        let skill = SkillSpec {
            types: &["Spell", "Buff"],
            tags: serde_json::json!([{"type": "GlobalEffect", "effectType": "Buff"}]),
            ..SkillSpec::spell(id, "guard_armour", [armor, armor], "Armour")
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

/// The build of `spec` with main group `main`, and its groups after `with_granted_groups`.
fn synced(spec: &Spec<'_>, main: u32) -> Res<(BuildDocument, Option<BuildDocument>)> {
    let mut doc = crate::build_xml(spec)?;
    doc.meta.main_socket_group = main;
    let (tree, data, constants) = (crate::tree(&[START_NODE])?, data()?, crate::constants()?);
    let game = Poe1GameData {
        tree: &tree,
        data: &data,
        constants: &constants,
        parser: crate::parser(),
    };
    let synced = with_granted_groups(&doc, &game)?;
    if let Some(synced) = &synced {
        // A second pass changes nothing.
        assert_eq!(with_granted_groups(synced, &game)?, None);
    }
    Ok((doc, synced))
}

/// A user group of a gem that no item grants.
const PLAIN_GROUP: &str = "<Skill enabled=\"true\"><Gem nameSpec=\"TestStrike\" level=\"1\" \
    quality=\"0\" enabled=\"true\" count=\"1\"/></Skill>";

#[test]
fn the_build_gets_the_group_of_a_granted_skill() -> TestResult {
    let gear = [Gear {
        slot: "Body Armour",
        text: item("Plate Vest", &["Grants Level 2 Determination"]),
    }];
    let spec = Spec {
        gear: &gear,
        groups: PLAIN_GROUP,
        ..Spec::default()
    };
    let (_, synced) = synced(&spec, 1)?;
    let synced = synced.ok_or("no group added")?;
    let groups = &synced.skill_sets[0].groups;
    assert_eq!(groups.len(), 2);
    let group = &groups[1];
    let source = group.source.as_deref();
    assert_eq!(source, Some("Item:1:Test Item, Plate Vest"));
    assert_eq!(group.slot.as_deref(), Some("Body Armour"));
    assert_eq!(group.label.as_deref(), Some(""));
    let gem = &group.gems[0];
    assert_eq!(gem.skill_id.as_deref(), Some("Determination"));
    assert_eq!(gem.level, Some(2));
    Ok(())
}

#[test]
fn the_group_of_a_removed_item_goes_and_the_main_number_stays() -> TestResult {
    // Upstream removes the group, keeps the number of the main group, and limits it to the list
    // (`CalcSetup.lua:1607-1651`).
    let groups = format!(
        "{PLAIN_GROUP}{SAVED_GROUP}{}",
        PLAIN_GROUP.replace("1\"", "2\"")
    );
    let spec = Spec {
        groups: &groups,
        ..Spec::default()
    };
    for (main, expected) in [(1, 1), (2, 2), (3, 2)] {
        let (doc, synced) = synced(&spec, main)?;
        let synced = synced.ok_or("no group removed")?;
        let mut kept = doc.skill_sets[0].groups.clone();
        kept.remove(1);
        assert_eq!(synced.skill_sets[0].groups, kept);
        assert_eq!(synced.meta.main_socket_group, expected, "main group {main}");
    }
    Ok(())
}

#[test]
fn the_items_of_both_weapon_sets_grant_their_groups() -> TestResult {
    // Upstream collects the skills of all slots before it skips the other weapon set
    // (`CalcSetup.lua:840-856`). With a sword in `Weapon 1` and a wand in `Weapon 1 Swap`, it
    // gives a group for each in both weapon sets, with the slot names of the item set.
    let gear = [
        Gear {
            slot: "Weapon 1",
            text: item("Rusted Sword", &["Grants Level 3 Determination"]),
        },
        Gear {
            slot: "Weapon 1 Swap",
            text: item("Test Wand", &["Grants Level 2 Determination"]),
        },
    ];
    for second_weapon_set in [false, true] {
        let spec = Spec {
            gear: &gear,
            groups: PLAIN_GROUP,
            second_weapon_set,
            ..Spec::default()
        };
        let (_, synced) = synced(&spec, 1)?;
        let synced = synced.ok_or("no group added")?;
        let groups: Vec<_> = synced.skill_sets[0].groups[1..]
            .iter()
            .map(|group| (group.slot.as_deref(), group.gems[0].level))
            .collect();
        let expected = [
            (Some("Weapon 1"), Some(3)),
            (Some("Weapon 1 Swap"), Some(2)),
        ];
        assert_eq!(groups, expected, "second weapon set: {second_weapon_set}");
    }
    Ok(())
}
