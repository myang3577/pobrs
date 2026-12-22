//! Modifiers of the attacks with each hand.

use pob_core::CalcRequest;
use pob_core::mod_db::ModType;

use super::{calculate, query};
use crate::calc::fixtures::START_NODE;
use crate::{Gear, Node, Spec, TestResult, item};

const PRECISE_TECHNIQUE: Node = Node(
    63_620,
    "Precise Technique",
    "keystone",
    &["40% more Attack Damage if Accuracy Rating is higher than Maximum Life"],
);

/// The factors of the damage of the main hand and the off hand, whose weapons have the modifiers
/// `main` and `off`.
fn more_damage(main: &str, off: &str) -> Result<Vec<f64>, Box<dyn std::error::Error>> {
    let weapon = |slot, line| Gear {
        slot,
        text: item("Rusted Sword", &["Quality: 0", line]),
    };
    let gear = [weapon("Weapon 1", main), weapon("Weapon 2", off)];
    let spec = Spec {
        gear: &gear,
        skill: true,
        nodes: &[63_620],
        ..Spec::default()
    };
    let queries = ["weapon1", "weapon2"].map(|hand| query("Damage", ModType::More, hand));
    let request = CalcRequest {
        queries: &queries.each_ref(),
        ..CalcRequest::default()
    };
    let response = calculate(&spec, &[START_NODE, PRECISE_TECHNIQUE], &request)?;
    Ok(response.mods.iter().map(|result| result.total).collect())
}

#[test]
fn each_hand_has_the_modifiers_of_its_own_hit() -> TestResult {
    let (accurate, plain) = ("+90000 to Accuracy Rating", "Adds 1 to 2 Fire Damage");
    assert_eq!(more_damage(plain, plain)?, [1.0, 1.0]);
    assert_eq!(more_damage(plain, accurate)?, [1.0, 1.4]);
    assert_eq!(more_damage(accurate, plain)?, [1.4, 1.0]);
    Ok(())
}

#[test]
fn unarmed_attacks_have_the_accuracy_of_the_main_hand() -> TestResult {
    let gear = [Gear {
        slot: "Weapon 1",
        text: item("Rusted Sword", &["Quality: 0"]),
    }];
    let accuracy = |gear: &[Gear]| {
        let spec = Spec {
            gear,
            skill: true,
            ..Spec::default()
        };
        let output = calculate(&spec, &[START_NODE], &CalcRequest::default())?.output;
        Ok::<_, Box<dyn std::error::Error>>(output.stat("MainHand.Accuracy"))
    };
    let unarmed = accuracy(&[])?;
    assert!(unarmed > 0.0);
    assert_eq!(unarmed, accuracy(&gear)?);
    Ok(())
}
