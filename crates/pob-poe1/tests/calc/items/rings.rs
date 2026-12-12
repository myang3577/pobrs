//! Rings, influenced items, and Kalandra's Touch.

use pob_poe1::calc::Poe1CalcOutput;

use crate::calc::fixtures::{START_NODE, run_with_extra_bases};
use crate::{Gear, Node, Spec, TestResult};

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

#[test]
fn kalandras_touch_copies_the_lines_of_its_own_slot() -> TestResult {
    // Upstream copies the other ring as it is in the slot of Kalandra's Touch
    // (`slotModList[slot.slotNum]`, `CalcSetup.lua:1225`). With Shavronne's Revelation in the left
    // slot, the copy in the right slot gives 250 mana, not 300 energy shield.
    let node = Node(2, "Empty", "notable", &[]);
    let lines =
        "Left ring slot: +300 to maximum Energy Shield\nRight ring slot: +250 to maximum Mana";
    let left = || Gear {
        slot: "Ring 1",
        text: format!("Rarity: RARE\nTest Ring\nCoral Ring\nItem Level: 80\nImplicits: 0\n{lines}"),
    };
    let kalandra = Gear {
        slot: "Ring 2",
        text: "Rarity: UNIQUE\nKalandra's Touch\nCoral Ring\nItem Level: 80\nImplicits: 0\nReflects opposite Ring"
            .to_owned(),
    };
    let pools = |gear: &[Gear]| -> Result<(f64, f64), Box<dyn std::error::Error>> {
        let out = run_gear(&node, gear, &RING_BASES)?;
        Ok((out.stat("EnergyShield"), out.stat("Mana")))
    };
    let (shield, mana) = pools(&[left(), ring("RARE", "Ring 2")])?;
    assert_eq!(pools(&[left(), kalandra])?, (shield, mana + 250.0));
    Ok(())
}
