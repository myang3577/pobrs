//! The rows of the Calcs comparison whose breakdowns differ (`calcRowMatchesBetweenBuilds`).

use pob_core::Game;

use super::tests::build_xml;
use crate::tests::game_data;
use crate::{CalcsSide, CalcsSkillTarget, calcs_breakdown_differences, import_build_input};

type TestResult = Result<(), Box<dyn std::error::Error>>;

/// The cell of the `Total` row of the life section of the display fixture.
const LIFE_TOTAL: &str = "1.0.1.0";

fn ring_xml(name: &str) -> String {
    format!(
        "<Items activeItemSet=\"1\"><Item id=\"1\">Rarity: UNIQUE\n{name}\nGold Ring\n\
         Implicits: 0\n+10 to maximum Life</Item>\
         <ItemSet id=\"1\"><Slot name=\"Ring 1\" itemId=\"1\"/></ItemSet></Items>"
    )
}

#[test]
fn life_from_another_item_is_a_difference_with_the_same_value() -> TestResult {
    let game_data = game_data(Game::Poe1)?;
    let target = CalcsSkillTarget::default();
    let band = import_build_input(&build_xml(10, "1", &ring_xml("Band")))?;
    let other_band = import_build_input(&build_xml(10, "1", &ring_xml("Band")))?;
    let lo = import_build_input(&build_xml(10, "1", &ring_xml("Loop")))?;
    let side = |doc| CalcsSide {
        doc,
        target: &target,
    };
    let differing = calcs_breakdown_differences(&game_data, side(&band), side(&lo))?;
    assert_eq!(differing, [LIFE_TOTAL.to_owned()].into());
    let same = calcs_breakdown_differences(&game_data, side(&band), side(&other_band))?;
    assert_eq!(same, [].into());
    Ok(())
}
