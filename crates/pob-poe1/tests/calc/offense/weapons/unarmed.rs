//! The unarmed attack of the class, from the client `Characters` table.

use crate::calc::fixtures::{START_NODE, constants_with_marauder, eval_main};
use crate::{Spec, TestResult, data};

#[test]
fn the_unarmed_attack_uses_the_class_row_of_the_characters_table() -> TestResult {
    let constants = constants_with_marauder(|marauder| {
        marauder.min_damage = 3;
        marauder.max_damage = 11;
        marauder.unarmed_attack_rate = 2.0;
    })?;
    let spec = Spec {
        skill: true,
        ..Spec::default()
    };
    let out = eval_main(&data()?, &constants, &spec, &[START_NODE])?;
    assert_eq!(out.stat("MainHand.PhysicalMinBase"), 3.0);
    assert_eq!(out.stat("MainHand.PhysicalMaxBase"), 11.0);
    assert!((out.stat("Speed") - 2.0).abs() < 1e-9);
    Ok(())
}

#[test]
fn a_class_without_a_characters_row_does_not_calculate() -> TestResult {
    let constants = constants_with_marauder(|_| {})?;
    let witch = Spec {
        class: "Witch",
        skill: true,
        ..Spec::default()
    };
    // The Witch has no row in these constants, so the build cannot be calculated.
    assert!(eval_main(&data()?, &constants, &witch, &[START_NODE]).is_err());
    Ok(())
}
