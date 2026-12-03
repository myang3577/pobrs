//! Regression tests of `rev-phase4-wave11` `PoE` 1 findings and non-damaging ailments.

use pob_poe1::calc::{Poe1CalcOutput, calculate_build_with_constants};

use crate::{
    Gear, Node, START, Spec, TestResult, base_json, build_xml, constants, data, run_with_constants,
    tree,
};

const START_NODE: Node = Node(START, "Marauder", "class_start", &[]);

pub(super) fn run_with_extra_bases(
    spec: &Spec<'_>,
    nodes: &[Node],
    bases: &[(&str, &str)],
) -> Result<Poe1CalcOutput, Box<dyn std::error::Error>> {
    // The base lookup index is built when the bundle is deserialised.
    let mut value = serde_json::to_value(data()?)?;
    let list = value["bases"].as_array_mut().ok_or("missing bases")?;
    for (name, item_type) in bases {
        list.push(base_json(
            name,
            item_type,
            &serde_json::Value::Null,
            &serde_json::Value::Null,
        ));
    }
    let bundle: pob_data_gen::game_data::GameDataBundle = serde_json::from_value(value)?;
    Ok(calculate_build_with_constants(
        &build_xml(spec)?,
        &tree(nodes)?,
        &bundle,
        Some(&constants()?),
    )?)
}

fn ring(rarity: &str, slot: &'static str) -> Gear {
    Gear {
        slot,
        text: format!("Rarity: {rarity}\nTest Ring\nCoral Ring\nItem Level: 80\nImplicits: 0\n"),
    }
}

fn node_clone(node: &Node) -> Node {
    Node(node.0, node.1, node.2, node.3)
}

/// Calculates a build with one allocated notable and the given gear.
fn run_gear(
    node: &Node,
    gear: &[Gear],
    bases: &[(&str, &str)],
) -> Result<Poe1CalcOutput, Box<dyn std::error::Error>> {
    let spec = Spec {
        nodes: &[2],
        gear,
        ..Spec::default()
    };
    run_with_extra_bases(&spec, &[START_NODE, node_clone(node)], bases)
}

const RING_BASES: [(&str, &str); 1] = [("Coral Ring", "Ring")];

#[test]
fn magic_ring_crit_mod_needs_a_magic_ring_in_the_left_slot() -> TestResult {
    let node = Node(
        2,
        "NoCrit",
        "notable",
        &["Take no extra damage from Critical Strikes if you have a Magic Ring in Left Slot"],
    );
    let reduction = |gear: &[Gear]| -> Result<f64, Box<dyn std::error::Error>> {
        Ok(run_gear(&node, gear, &RING_BASES)?.stat("CritExtraDamageReduction"))
    };
    assert_eq!(reduction(&[])?, 0.0);
    assert_eq!(reduction(&[ring("MAGIC", "Ring 1")])?, 100.0);
    assert_eq!(reduction(&[ring("RARE", "Ring 1")])?, 0.0);
    assert_eq!(reduction(&[ring("MAGIC", "Ring 2")])?, 0.0);
    Ok(())
}

#[test]
fn abyss_jewels_do_not_count_as_influenced_items() -> TestResult {
    let node = Node(
        2,
        "Shaped",
        "notable",
        &["+100 to maximum Life if 1 Shaper Items are equipped"],
    );
    let belt = |influence: &str| Gear {
        slot: "Belt",
        text: format!(
            "Rarity: RARE\nTest Belt\nLeather Belt\n{influence}Item Level: 80\nImplicits: 0\nHas 1 Abyssal Socket"
        ),
    };
    let jewel = Gear {
        slot: "Belt Abyssal Socket 1",
        text:
            "Rarity: RARE\nTest Eye\nMurderous Eye Jewel\nShaper Item\nItem Level: 80\nImplicits: 0"
                .to_owned(),
    };
    let bases = [("Leather Belt", "Belt"), ("Murderous Eye Jewel", "Jewel")];
    let life = |gear: &[Gear]| -> Result<f64, Box<dyn std::error::Error>> {
        Ok(run_gear(&node, gear, &bases)?.stat("Life"))
    };
    let base_life = life(&[belt("")])?;
    assert_eq!(life(&[belt(""), jewel])?, base_life);
    assert_eq!(life(&[belt("Shaper Item\n")])?, base_life + 100.0);
    Ok(())
}

fn shock_config(effect: &str) -> [&'static str; 2] {
    [
        r#"<Input name="conditionEnemyShocked" boolean="true"/>"#,
        Box::leak(
            format!(r#"<Input name="conditionShockEffect" number="{effect}"/>"#).into_boxed_str(),
        ),
    ]
}

#[test]
fn configured_shock_is_capped_and_raises_damage_taken_by_the_enemy() -> TestResult {
    let nodes = [START_NODE];
    let plain = run_with_constants(
        &Spec {
            skill: true,
            ..Spec::default()
        },
        &nodes,
    )?;
    let config = shock_config("25");
    let shocked = run_with_constants(
        &Spec {
            skill: true,
            config: &config,
            ..Spec::default()
        },
        &nodes,
    )?;
    assert_eq!(shocked.stat("CurrentShock"), 25.0);
    assert_eq!(shocked.stat("MaximumShock"), 50.0);
    assert_eq!(plain.stat("CurrentShock"), 0.0);
    let ratio = shocked.stat("TotalDPS") / plain.stat("TotalDPS");
    assert!((ratio - 1.25).abs() < 1e-9, "ratio {ratio}");
    let capped_config = shock_config("80");
    let capped = run_with_constants(
        &Spec {
            skill: true,
            config: &capped_config,
            ..Spec::default()
        },
        &nodes,
    )?;
    assert_eq!(capped.stat("CurrentShock"), 50.0);
    Ok(())
}

/// Average damage of a life-cost attack, with or without the added chaos damage node.
fn life_cost_average(dual_wield: bool, witchmark: bool) -> Result<f64, Box<dyn std::error::Error>> {
    let mut bundle = data()?;
    for skill in bundle.skills.iter_mut().filter(|s| s.id == "TestStrike") {
        for level in &mut skill.levels {
            level.cost.insert("Life".to_owned(), 50.0);
        }
    }
    let weapon = |slot| Gear {
        slot,
        text: crate::item("Rusted Sword", &["Quality: 0", "Physical Damage: 15"]),
    };
    let mut gear = vec![weapon("Weapon 1")];
    if dual_wield {
        gear.push(weapon("Weapon 2"));
    }
    let node = Node(
        2,
        "Witchmark",
        "notable",
        &[
            "Skills gain added Chaos Damage equal to 50% of Life Cost, if Life Cost is not higher than the maximum you could spend",
        ],
    );
    let spec = Spec {
        gear: &gear,
        skill: true,
        nodes: if witchmark { &[2] } else { &[] },
        ..Spec::default()
    };
    let out = crate::calc::defences::run_with_mods(bundle, &[], &spec, &[START_NODE, node])?;
    Ok(out.stat("AverageDamage"))
}

#[test]
fn off_hand_gains_life_cost_added_chaos_damage() -> TestResult {
    let baseline = life_cost_average(false, false)?;
    let single = life_cost_average(false, true)?;
    // The node must parse and add damage, or the hand comparison below proves nothing.
    assert!(single > baseline, "{single} should exceed {baseline}");
    // Both hands hold the same sword, so the average only matches when both gain the chaos.
    let dual = life_cost_average(true, true)?;
    assert!((dual - single).abs() < 1e-9, "{dual} vs {single}");
    assert!(dual > life_cost_average(true, false)?);
    Ok(())
}

#[test]
fn spell_block_scales_with_attack_block_chance() -> TestResult {
    let nodes = [
        START_NODE,
        Node(
            2,
            "Block",
            "notable",
            &["+30% Chance to Block Attack Damage"],
        ),
        Node(
            3,
            "Mastery",
            "notable",
            &["+1% Chance to Block Spell Damage per 5% Chance to Block Attack Damage"],
        ),
    ];
    let spec = Spec {
        nodes: &[2, 3],
        ..Spec::default()
    };
    let out = crate::calc::defences::run_with_mods(data()?, &[], &spec, &nodes)?;
    assert_eq!(out.stat("BlockChance"), 30.0);
    assert_eq!(out.stat("SpellBlockChance"), 6.0);
    Ok(())
}

#[test]
fn spell_block_per_attack_block_survives_cannot_block_attacks() -> TestResult {
    let nodes = [
        START_NODE,
        Node(
            2,
            "Block",
            "notable",
            &[
                "+30% Chance to Block Attack Damage",
                "Cannot Block Attack Damage",
                "+1% Chance to Block Spell Damage per 5% Chance to Block Attack Damage",
            ],
        ),
    ];
    let spec = Spec {
        nodes: &[2],
        ..Spec::default()
    };
    let out = crate::calc::defences::run_with_mods(data()?, &[], &spec, &nodes)?;
    assert_eq!(out.stat("BlockChance"), 0.0);
    assert_eq!(out.stat("SpellBlockChance"), 6.0);
    Ok(())
}

#[test]
fn gem_level_keywords_match_every_word_or_the_gem_name() -> TestResult {
    let level = |lines: &'static [&'static str]| -> Result<f64, Box<dyn std::error::Error>> {
        let nodes = [START_NODE, Node(2, "Levels", "notable", lines)];
        let spec = Spec {
            skill: true,
            nodes: &[2],
            ..Spec::default()
        };
        Ok(crate::calc::defences::run_with_mods(data()?, &[], &spec, &nodes)?.stat("GemLevel"))
    };
    let base = level(&["+0 to Level of all Spell Skill Gems"])?;
    assert_eq!(
        level(&["+1 to Level of all Melee Attack Skill Gems"])?,
        base + 1.0
    );
    assert_eq!(
        level(&["+1 to Level of all Attack Skill Gems"])?,
        base + 1.0
    );
    assert_eq!(level(&["+1 to Level of all TestStrike Gems"])?, base + 1.0);
    assert_eq!(
        level(&["+1 to Level of all Spell Attack Skill Gems"])?,
        base
    );
    Ok(())
}
