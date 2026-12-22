//! Class base stats, level scaling, attribute bonuses, passive tree, and bandit rewards.

use crate::calc::fixtures::{START_NODE, run_with_extra_bases};
use crate::{Gear, Node, Spec, TestResult, item, run};

const TEMPLE: Node = Node(2, "Strong", "normal", &["+100 to Strength"]);
const LIFE: Node = Node(
    3,
    "Vitality",
    "normal",
    &["+40 to maximum Life", "10% increased maximum Life"],
);

#[test]
fn class_base_attributes_and_level_one_pools() -> TestResult {
    let out = run(&Spec::default(), &[START_NODE])?;
    assert_eq!(out.stat("Str"), 32.0);
    assert_eq!(out.stat("Dex"), 14.0);
    assert_eq!(out.stat("Int"), 14.0);
    // 38 + 12 * 1 base life, plus 1 life per 2 Str.
    assert_eq!(out.stat("Life"), 50.0 + 16.0);
    assert_eq!(out.stat("Mana"), 40.0 + 7.0);
    Ok(())
}

#[test]
fn level_scales_life_and_mana() -> TestResult {
    let spec = Spec {
        level: 100,
        ..Spec::default()
    };
    let out = run(&spec, &[START_NODE])?;
    assert_eq!(out.stat("Life"), 38.0 + 1200.0 + 16.0);
    assert_eq!(out.stat("Mana"), 34.0 + 600.0 + 7.0);
    Ok(())
}

#[test]
fn level_is_clamped_to_one_through_one_hundred() -> TestResult {
    let high = run(
        &Spec {
            level: 250,
            ..Spec::default()
        },
        &[START_NODE],
    )?;
    let max = run(
        &Spec {
            level: 100,
            ..Spec::default()
        },
        &[START_NODE],
    )?;
    assert_eq!(high.stat("Life"), max.stat("Life"));
    Ok(())
}

#[test]
fn inherent_attribute_bonuses() -> TestResult {
    let out = run(
        &Spec {
            nodes: &[2],
            ..Spec::default()
        },
        &[START_NODE, TEMPLE],
    )?;
    assert_eq!(out.stat("Str"), 132.0);
    assert_eq!(out.stat("Life"), 50.0 + 66.0);
    // 1 percent increased Evasion per 5 Dex, and 1 Accuracy per 2 Dex is not part of the output.
    assert_eq!(out.stat("Evasion"), (15.0_f64 * 1.02).round());
    Ok(())
}

#[test]
fn passive_tree_nodes_add_modifiers() -> TestResult {
    let spec = Spec {
        nodes: &[3],
        ..Spec::default()
    };
    let out = run(&spec, &[START_NODE, LIFE])?;
    assert_eq!(out.stat("Life"), ((50.0 + 16.0 + 40.0) * 1.1_f64).round());
    Ok(())
}

#[test]
fn bandit_rewards() -> TestResult {
    let bandit = |name: &str| format!("<Input string=\"{name}\" name=\"bandit\"/>");
    let oak = bandit("Oak");
    let alira = bandit("Alira");
    let kraityn = bandit("Kraityn");
    let none = run(&Spec::default(), &[START_NODE])?;
    let with = |input: &str| {
        run(
            &Spec {
                config: &[input],
                ..Spec::default()
            },
            &[START_NODE],
        )
    };
    assert_eq!(with(&oak)?.stat("Life"), none.stat("Life") + 40.0);
    assert_eq!(
        with(&alira)?.stat("FireResistTotal"),
        none.stat("FireResistTotal") + 15.0
    );
    assert_eq!(with(&kraityn)?.stat("MovementSpeedMod"), 1.08);
    assert_eq!(none.stat("MovementSpeedMod"), 1.0);
    Ok(())
}

#[test]
fn kitava_penalty_and_override() -> TestResult {
    let none = run(&Spec::default(), &[START_NODE])?;
    assert_eq!(none.stat("FireResist"), -60.0);
    assert_eq!(none.stat("ChaosResist"), -60.0);
    let input = "<Input number=\"0\" name=\"resistancePenalty\"/>";
    let cleared = run(
        &Spec {
            config: &[input],
            ..Spec::default()
        },
        &[START_NODE],
    )?;
    assert_eq!(cleared.stat("FireResist"), 0.0);
    Ok(())
}

#[test]
fn unknown_class_is_an_error() -> TestResult {
    use pob_poe1::calc::CalcError;
    let doc = crate::build_xml(&Spec::default())?;
    let mut tree = crate::tree(&[START_NODE])?;
    tree.classes.clear();
    let result = pob_poe1::calc::calculate_build(
        &doc,
        &tree,
        &crate::data()?,
        &crate::constants()?,
        crate::parser(),
    );
    assert!(matches!(result, Err(CalcError::UnknownClass(_))));
    Ok(())
}

#[test]
fn anointed_notables_count_as_tree_modifiers() -> TestResult {
    let gear = [Gear {
        slot: "Amulet",
        text: item("Gold Amulet", &["Allocates Vitality Notable"]),
    }];
    let notable = Node(
        4,
        "Vitality Notable",
        "notable",
        &["12% increased maximum Life"],
    );
    let spec = Spec {
        gear: &gear,
        ..Spec::default()
    };
    let out = run(&spec, &[START_NODE, notable])?;
    // `Spec:LifeInc` sums the modifiers with a tree source, which includes anoints.
    assert_eq!(out.stat("Spec:LifeInc"), 12.0);
    Ok(())
}

#[test]
fn ring_three_anoint_needs_the_extra_ring_slot() -> TestResult {
    let gear = [Gear {
        slot: "Ring 3",
        text: item("Gold Ring", &["Allocates Vitality Notable"]),
    }];
    let notable = Node(
        4,
        "Vitality Notable",
        "notable",
        &["12% increased maximum Life"],
    );
    let extra_ring = Node(5, "Unseen Hand", "notable", &["+1 Ring Slot"]);
    let spec = Spec {
        gear: &gear,
        ..Spec::default()
    };
    let nodes = [START_NODE, notable, extra_ring];
    // The item in `Ring 3` is ignored, so it cannot grant the notable.
    assert_eq!(run(&spec, &nodes)?.stat("Spec:LifeInc"), 0.0);
    let spec = Spec {
        nodes: &[5],
        ..spec
    };
    assert_eq!(run(&spec, &nodes)?.stat("Spec:LifeInc"), 12.0);
    Ok(())
}

#[test]
fn a_hitting_main_skill_implies_hit_recently_but_not_killed_recently() -> TestResult {
    let cfg = r#"<Input name="customMods" string="+30 to Dexterity if you've Hit Recently&#10;+50 to Dexterity if you've Killed Recently"/>"#;
    let spec = Spec {
        skill: true,
        ..Spec::default()
    };
    let plain = run(&spec, &[START_NODE])?;
    let out = run(
        &Spec {
            config: &[cfg],
            ..spec
        },
        &[START_NODE],
    )?;
    assert_eq!(out.stat("Dex"), plain.stat("Dex") + 30.0);
    Ok(())
}

const AVATAR: Node = Node(
    2,
    "Avatar of Fire",
    "keystone",
    &[
        "50% of Physical, Cold and Lightning Damage Converted to Fire Damage",
        "Deal no Non-Fire Damage",
    ],
);

#[test]
fn a_keystone_from_several_sources_applies_once() -> TestResult {
    let gear = [Gear {
        slot: "Weapon 1",
        text: item("Rusted Sword", &["Quality: 0", "Physical Damage: 15"]),
    }];
    let fire_average =
        |nodes: &[u32], config: &[&str]| -> Result<f64, Box<dyn std::error::Error>> {
            let spec = Spec {
                gear: &gear,
                skill: true,
                nodes,
                config,
                ..Spec::default()
            };
            Ok(run(&spec, &[START_NODE, AVATAR])?.stat("MainHand.FireHitAverage"))
        };
    let granted = r#"<Input name="conditionHaveVulconus" boolean="true"/>"#;
    let resist = r#"<Input name="enemyFireResist" number="0"/>"#;
    let tree_only = fire_average(&[2], &[resist])?;
    let config_only = fire_average(&[], &[granted, resist])?;
    assert!(tree_only > 0.0);
    assert_eq!(config_only, tree_only);
    let line = r#"<Input name="customMods" string="Avatar of Fire"/>"#;
    assert_eq!(fire_average(&[], &[line, resist])?, tree_only);
    // A second 50% conversion would turn all physical damage into fire.
    assert_eq!(fire_average(&[2], &[granted, resist])?, tree_only);
    assert_eq!(fire_average(&[2], &[line, granted, resist])?, tree_only);
    Ok(())
}

const LONE_MESSENGER: Node = Node(
    3,
    "Lone Messenger",
    "keystone",
    &["Your Aura Skills are Disabled"],
);

#[test]
fn a_keystone_of_a_custom_modifier_does_not_disable_skills() -> TestResult {
    // Upstream merges the keystones of items and custom modifiers after it builds the skills
    // (`CalcPerform.lua:1315`). With Herald of Ash and Lone Messenger as a custom modifier, the
    // aura of the base build still reserves mana: 592 upstream.
    let aura = "<Skill enabled=\"true\" slot=\"\"><Gem nameSpec=\"Determination\" \
        skillId=\"Determination\" level=\"1\" quality=\"0\" enabled=\"true\" count=\"1\"/></Skill>";
    let line = r#"<Input name="customMods" string="Lone Messenger"/>"#;
    let armor = |nodes: &[u32], config: &[&str]| {
        let spec = Spec {
            nodes,
            groups: aura,
            config,
            ..Spec::default()
        };
        run(&spec, &[START_NODE, LONE_MESSENGER]).map(|out| out.stat("Armour"))
    };
    assert_eq!(armor(&[], &[])?, 100.0);
    assert_eq!(armor(&[3], &[])?, 0.0);
    assert_eq!(armor(&[], &[line])?, 100.0);
    Ok(())
}

#[test]
fn lines_for_a_boss_in_your_presence_need_the_boss() -> TestResult {
    let presence = r#"<Input name="customMods" string="While a Pinnacle Atlas Boss is in your Presence, +20% to Fire Resistance"/>"#;
    let with = |config: &[&str]| {
        let spec = Spec {
            config,
            ..Spec::default()
        };
        run(&spec, &[START_NODE])
    };
    for (boss, bonus) in [("None", 0.0), ("Boss", 0.0), ("Pinnacle", 20.0)] {
        let boss = format!(r#"<Input name="enemyIsBoss" string="{boss}"/>"#);
        let plain = with(&[&boss])?.stat("FireResist");
        let resist = with(&[&boss, presence])?.stat("FireResist");
        assert_eq!(resist, plain + bonus, "{boss}");
    }
    Ok(())
}

/// Life of a character with an allocated `line` and one item, which gives 100 life.
fn item_life(
    slot: &'static str,
    base: (&str, &str),
    line: &'static [&'static str],
) -> Result<f64, Box<dyn std::error::Error>> {
    let gear = [
        Gear {
            slot: "Weapon 1",
            text: item("Test Bow", &[]),
        },
        Gear {
            slot,
            text: item(base.0, &["+100 to maximum Life"]),
        },
    ];
    let spec = Spec {
        gear: &gear,
        nodes: &[2],
        ..Spec::default()
    };
    let nodes = [START_NODE, Node(2, "Line", "normal", line)];
    run_with_extra_bases(&spec, &nodes, &[base, ("Test Bow", "Bow")]).map(|out| out.stat("Life"))
}

#[test]
fn bonuses_from_equipment_scale() -> TestResult {
    let more = |slot, base, line: &'static [&'static str]| {
        let scaled = item_life(slot, base, line)?;
        item_life(slot, base, &[]).map(|plain| scaled - plain)
    };
    let gloves = &["20% increased bonuses gained from Equipped Gloves"];
    assert_eq!(more("Gloves", ("Test Gloves", "Gloves"), gloves)?, 20.0);
    let boots = &["20% reduced bonuses gained from Equipped Boots"];
    assert_eq!(more("Boots", ("Test Boots", "Boots"), boots)?, -20.0);
    let quiver = &["20% increased bonuses gained from Equipped Quiver"];
    assert_eq!(more("Weapon 2", ("Test Quiver", "Quiver"), quiver)?, 20.0);
    Ok(())
}

#[test]
fn an_item_or_a_passive_can_disable_an_item() -> TestResult {
    let armor = |line: &str, nodes: &[u32], config: &[&str]| {
        let gear = [
            Gear {
                slot: "Weapon 1",
                text: item("Rusted Sword", &[line]),
            },
            Gear {
                slot: "Body Armour",
                text: item("Plate Vest", &[]),
            },
        ];
        let spec = Spec {
            gear: &gear,
            nodes,
            config,
            ..Spec::default()
        };
        let node = Node(2, "Bare", "notable", &["Can't use Chest armour"]);
        run(&spec, &[START_NODE, node]).map(|out| out.stat("Armour"))
    };
    assert_eq!(armor("", &[], &[])?, 100.0);
    assert_eq!(armor("Can't use Chest armour", &[], &[])?, 0.0);
    assert_eq!(armor("", &[2], &[])?, 0.0);
    let ignore = r#"<Input name="ignoreItemDisablers" boolean="true"/>"#;
    assert_eq!(armor("", &[2], &[ignore])?, 100.0);
    Ok(())
}

#[test]
fn an_item_in_a_slot_of_another_type_is_not_worn() -> TestResult {
    // Upstream unequips it when it loads the build (`ItemSlotControl:Populate`).
    let armor = |slot: &'static str| {
        let gear = [Gear {
            slot,
            text: item("Plate Vest", &[]),
        }];
        let spec = Spec {
            gear: &gear,
            ..Spec::default()
        };
        run(&spec, &[START_NODE]).map(|out| out.stat("Armour"))
    };
    assert_eq!(armor("Body Armour")?, 100.0);
    assert_eq!(armor("Helmet")?, 0.0);
    Ok(())
}

#[test]
fn the_highest_attribute_requirement_names_its_item() -> TestResult {
    let gear = [Gear {
        slot: "Weapon 1",
        text: item("Rusted Sword", &["+500 Strength Requirement"]),
    }];
    let spec = Spec {
        gear: &gear,
        ..Spec::default()
    };
    let out = run(&spec, &[START_NODE])?;
    assert_eq!(out.stat("ReqStr"), 500.0);
    let text = |name: &str| out.text.get(name).map(String::as_str);
    assert_eq!(text("ReqStrItem.source"), Some("Item"));
    assert_eq!(
        text("ReqStrItem.sourceItem.name"),
        Some("Test Item, Rusted Sword")
    );
    Ok(())
}
