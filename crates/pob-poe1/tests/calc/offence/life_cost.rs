//! Life cost and added chaos damage from life.

use crate::{Gear, Node, START, Spec, TestResult, data};

use crate::calc::fixtures::{START_NODE, SkillSpec, add_skill, eval_bundle};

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
    let out = crate::calc::fixtures::run_with_mods(bundle, &[], &spec, &[START_NODE, node])?;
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
fn life_cost_scales_added_chaos_damage_when_affordable() -> TestResult {
    let mut bundle = data()?;
    let spell = SkillSpec::spell("PlainSpell", "spell_min_fire", [100.0, 100.0], "FireMin");
    add_skill(&mut bundle, &spell)?;
    let group = r#"<Skill enabled="true" mainActiveSkill="1" slot=""><Gem nameSpec="PlainSpell" skillId="PlainSpell" level="1" quality="0" enabled="true" count="1"/></Skill>"#;
    let notable = Node(
        2,
        "Witchmark",
        "notable",
        &[
            "Spells Cost +10% of Life",
            "Skills gain added Chaos Damage equal to 50% of Life Cost, if Life Cost is not higher than the maximum you could spend",
        ],
    );
    let spec = Spec {
        nodes: &[2],
        groups: group,
        ..Spec::default()
    };
    let out = eval_bundle(
        &spec,
        &[Node(START, "Marauder", "class_start", &[]), notable],
        &bundle,
        true,
    )?;
    let life = out.stat("Life");
    let cost = (life * 0.1).floor();
    assert!(
        (out.stat("LifeCost") - cost).abs() < 1e-9,
        "{}",
        out.stat("LifeCost")
    );
    assert!((out.stat("ChaosMinBase") - (cost * 0.5).floor()).abs() < 1e-9);
    assert!((out.stat("ChaosMaxBase") - (cost * 0.5).floor()).abs() < 1e-9);
    Ok(())
}
