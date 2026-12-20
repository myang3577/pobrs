//! The config rows of the compare power report (`CompareTab.lua`, "Config Options").

use pob_core::Game;
use pob_data_gen::game_data::{ConfigOption, ConfigOptionValue};

use crate::tests::game_data;
use crate::{BuildState, CancelToken, ComparePowerCategories, ComparePowerCategory, WorkProgress};

type TestResult = Result<(), Box<dyn std::error::Error>>;

const CONFIG: ComparePowerCategories = ComparePowerCategories {
    tree: false,
    items: false,
    skill_gems: false,
    support_gems: false,
    config: true,
};

/// A `PoE` 1 build whose active config set has `inputs`.
fn build_xml(inputs: &str) -> String {
    format!(
        "<PathOfBuilding><Build level=\"10\" className=\"Marauder\" mainSocketGroup=\"1\"/>\
         <Tree activeSpec=\"1\"><Spec treeVersion=\"3_30\" title=\"Main\" classId=\"1\" nodes=\"1\"/></Tree>\
         <Config activeConfigSet=\"1\"><ConfigSet id=\"1\">{inputs}</ConfigSet></Config>\
         </PathOfBuilding>"
    )
}

const POWER_CHARGES: &str = "<Input name=\"usePowerCharges\" boolean=\"true\"/>";

/// The config rows for `PowerCharges` of the build with `own` inputs against the build with
/// `other` inputs. `edit` changes the `usePowerCharges` option first.
fn rows(
    own: &str,
    other: &str,
    edit: impl Fn(&mut ConfigOption),
) -> Result<Vec<(String, f64)>, Box<dyn std::error::Error>> {
    let mut game_data = game_data(Game::Poe1)?;
    let options = game_data.data.config_options.iter_mut();
    let option = options
        .flat_map(|section| section.options.iter_mut())
        .find(|option| option.name == "usePowerCharges")
        .ok_or("no usePowerCharges option")?;
    edit(option);
    let mut state = BuildState::new();
    state.load_game_data(game_data);
    state.import_build(&build_xml(own))?;
    state.add_compared_build(&build_xml(other), "Other")?;
    let report = state.compare_power_snapshot(0)?.compute(
        "PowerCharges",
        CONFIG,
        &CancelToken::new(),
        &WorkProgress::new(),
    )?;
    assert!(
        report
            .rows
            .iter()
            .all(|row| row.category == ComparePowerCategory::Config)
    );
    Ok(report
        .rows
        .into_iter()
        .map(|row| (row.name, row.impact))
        .collect())
}

#[test]
fn a_condition_that_only_the_active_build_sets_is_removed() -> TestResult {
    assert_eq!(
        rows(POWER_CHARGES, "", |_| {})?,
        [("usePowerCharges  (Yes -> (not set))".to_owned(), -3.0)]
    );
    assert_eq!(
        rows("", POWER_CHARGES, |_| {})?,
        [("usePowerCharges  ((not set) -> Yes)".to_owned(), 3.0)]
    );
    Ok(())
}

#[test]
fn an_absent_input_of_the_compared_build_has_the_option_default() -> TestResult {
    let own = "<Input name=\"usePowerCharges\" boolean=\"false\"/>";
    let with_default = |option: &mut ConfigOption| {
        option.default = Some(ConfigOptionValue::Bool(true));
    };
    assert_eq!(
        rows(own, "", with_default)?,
        [("usePowerCharges  (No -> Yes)".to_owned(), 3.0)]
    );
    // The default of the active build equals the value of the compared build.
    assert_eq!(rows("", POWER_CHARGES, with_default)?, []);
    Ok(())
}

#[test]
fn an_option_without_apply_has_no_row() -> TestResult {
    let without_apply = |option: &mut ConfigOption| option.has_apply = false;
    assert_eq!(rows("", POWER_CHARGES, without_apply)?, []);
    Ok(())
}
