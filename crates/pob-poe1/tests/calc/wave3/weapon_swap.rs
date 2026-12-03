//! Weapon set II takes the swap weapons (`CalcSetup.lua:854-859`).

use crate::{Gear, Node, Spec, TestResult, item, run};

const GROUP: &str = r#"<Skill enabled="true" mainActiveSkill="1" slot=""><Gem nameSpec="TestStrike" level="1" quality="0" enabled="true" count="1"/></Skill>"#;

fn gear(sword_lines: &[&str]) -> Vec<Gear> {
    vec![
        Gear {
            slot: "Weapon 1",
            text: item("Rusted Sword", sword_lines),
        },
        Gear {
            slot: "Weapon 1 Swap",
            text: item("Test Wand", &["Adds 90 to 110 Physical Damage"]),
        },
    ]
}

fn dps(second_weapon_set: bool, nodes: &[u32]) -> Result<f64, Box<dyn std::error::Error>> {
    let defs = [
        Node(
            2,
            "Sword",
            "notable",
            &["100% increased Physical Damage with Swords"],
        ),
        Node(
            3,
            "Wand",
            "notable",
            &["100% increased Physical Damage with Wands"],
        ),
    ];
    let gear = gear(&[]);
    let spec = Spec {
        nodes,
        gear: &gear,
        groups: GROUP,
        second_weapon_set,
        ..Spec::default()
    };
    Ok(run(&spec, &defs)?.stat("TotalDPS"))
}

#[test]
fn second_weapon_set_uses_the_swap_weapon_stats() -> TestResult {
    let main = dps(false, &[])?;
    let swap = dps(true, &[])?;
    assert!(main > 0.0, "{main}");
    // The wand adds 90 to 110 physical damage to the base 10 to 20.
    assert!(swap > main * 3.0, "main {main}, swap {swap}");
    Ok(())
}

#[test]
fn second_weapon_set_changes_the_weapon_type() -> TestResult {
    let (base_main, base_swap) = (dps(false, &[])?, dps(true, &[])?);
    // The sword node helps only with the main set. The wand node helps only with the swap set.
    assert!(dps(false, &[2])? > base_main * 1.5);
    assert!((dps(true, &[2])? - base_swap).abs() < 1e-6);
    assert!((dps(false, &[3])? - base_main).abs() < 1e-6);
    assert!(dps(true, &[3])? > base_swap * 1.5);
    Ok(())
}
