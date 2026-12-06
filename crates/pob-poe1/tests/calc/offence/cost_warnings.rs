//! Cost warnings when the main skill costs more than the pool can pay (`Calcs.lua:425-443`).

use crate::calc::fixtures::{START_NODE, eval_main, rusted_sword};
use crate::{Spec, TestResult, constants, data};

fn strike_with_mana_cost(
    cost: f64,
) -> Result<pob_poe1::calc::Poe1CalcOutput, Box<dyn std::error::Error>> {
    let mut bundle = data()?;
    let skill = bundle
        .skills
        .iter_mut()
        .find(|s| s.id == "TestStrike")
        .ok_or("missing TestStrike")?;
    skill.levels[0].cost.insert("Mana".to_owned(), cost);
    let gear = rusted_sword();
    let spec = Spec {
        gear: &gear,
        skill: true,
        ..Spec::default()
    };
    eval_main(&bundle, &constants()?, &spec, &[START_NODE])
}

#[test]
fn mana_cost_above_unreserved_mana_sets_the_warning() -> TestResult {
    let expensive = strike_with_mana_cost(10_000.0)?;
    assert!(expensive.stat("ManaCost") > expensive.stat("ManaUnreserved"));
    assert_eq!(expensive.flags.get("ManaCostWarning"), Some(&true));

    let cheap = strike_with_mana_cost(1.0)?;
    assert!(cheap.stat("ManaCost") > 0.0);
    assert_eq!(cheap.flags.get("ManaCostWarning"), None);
    assert_eq!(cheap.flags.get("LifeCostWarning"), None);
    Ok(())
}
