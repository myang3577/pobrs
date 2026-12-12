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

const SWAP_AURA: &str = "<Skill enabled=\"true\" slot=\"Weapon 1 Swap\"><Gem nameSpec=\"Determination\" \
    skillId=\"Determination\" level=\"1\" quality=\"0\" enabled=\"true\" count=\"1\"/></Skill>";

fn swap_aura_armour(wand_lines: &[&str]) -> Result<f64, Box<dyn std::error::Error>> {
    let gear = vec![Gear {
        slot: "Weapon 1 Swap",
        text: item("Test Wand", wand_lines),
    }];
    let spec = Spec {
        gear: &gear,
        groups: SWAP_AURA,
        second_weapon_set: true,
        ..Spec::default()
    };
    Ok(run(&spec, &[Node(1, "Start", "normal", &[])])?.stat("Armour"))
}

#[test]
fn socketed_gem_level_applies_to_swap_weapon_group() -> TestResult {
    // The group slot loses " Swap", so it matches the `SocketedIn` tag of the swap wand
    // (`CalcSetup.lua:1688`).
    assert_eq!(swap_aura_armour(&[])?, 100.0);
    assert_eq!(swap_aura_armour(&["+1 to Level of Socketed Gems"])?, 120.0);
    Ok(())
}

fn inactive_swap_aura(main: bool) -> Result<(f64, f64), Box<dyn std::error::Error>> {
    let spec = Spec {
        groups: SWAP_AURA,
        // The group of the TestStrike skill comes first and is then the main group.
        skill: !main,
        ..Spec::default()
    };
    let out = run(&spec, &[Node(1, "Start", "normal", &[])])?;
    Ok((out.stat("Armour"), out.stat("ManaReserved")))
}

#[test]
fn main_group_in_the_other_weapon_set_has_its_buffs() -> TestResult {
    // Upstream creates the skills of the main group also in the other weapon set
    // (`CalcSetup.lua:1826`), so its aura applies and reserves mana. With the real Determination
    // upstream gives 164 armour and 24 mana reserved, and 27 and 0 when it is not the main group.
    let (armour, reserved) = inactive_swap_aura(true)?;
    assert_eq!(armour, 100.0);
    assert!(reserved > 0.0, "{reserved}");
    assert_eq!(inactive_swap_aura(false)?, (0.0, 0.0));
    Ok(())
}
