//! Check that the calculation of the shown build gives the values of the calculation that the
//! corpus checks. The shown build also records the breakdowns, lists the skills that the player
//! cannot pay, and finds how the build uses the config options.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Debug;

use pob_build::{GameData, UnifiedCalcOutput, evaluate_shown_build};
use pob_core::build_xml::BuildDocument;

use super::{Failure, FailureStage};

/// Number of differences in an error message.
const SHOWN_DIFFERENCES: usize = 5;

/// The flag that the list of the skills that the player cannot pay sets in `PoE` 2.
const LIST_FLAG: &str = "EnergyShieldProtectsMana";

/// Calculates `doc` as the app shows it and compares the values with `output`, the result of
/// `evaluate_build`.
///
/// # Errors
///
/// Returns `(FailureStage::Calc, _)` if the shown calculation fails, and
/// `(FailureStage::ShownBuild, _)` if a value differs.
pub(super) fn check_shown_build(
    doc: &BuildDocument,
    game_data: &GameData,
    output: &UnifiedCalcOutput,
) -> Result<(), Failure> {
    let shown =
        evaluate_shown_build(doc, game_data).map_err(|e| (FailureStage::Calc, e.to_string()))?;
    let differences = differences(output, &shown);
    if differences.is_empty() {
        return Ok(());
    }
    let shown_differences = &differences[..differences.len().min(SHOWN_DIFFERENCES)];
    Err((
        FailureStage::ShownBuild,
        format!(
            "the shown calculation changes {} values: {}",
            differences.len(),
            shown_differences.join("; ")
        ),
    ))
}

/// The values of `build` that `shown` does not have, and the values of `shown` that are not lists
/// of the shown build or breakdowns.
pub(super) fn differences(build: &UnifiedCalcOutput, shown: &UnifiedCalcOutput) -> Vec<String> {
    let mut differences = Vec::new();
    // Bit for bit, so a NaN equals itself.
    let same_number = |a: &f64, b: &f64| a.total_cmp(b).is_eq();
    map_differences(
        &mut differences,
        (&build.stats, &shown.stats),
        same_number,
        |_| false,
    );
    map_differences(
        &mut differences,
        (&build.flags, &shown.flags),
        bool::eq,
        |key| key == LIST_FLAG,
    );
    map_differences(
        &mut differences,
        (&build.strings, &shown.strings),
        String::eq,
        |key| key.ends_with("List"),
    );
    let fields: [(&str, &dyn Debug, &dyn Debug); 10] = [
        ("weapon_set", &build.weapon_set, &shown.weapon_set),
        ("warnings", &build.warnings, &shown.warnings),
        (
            "group_spirit_reservations",
            &build.group_spirit_reservations,
            &shown.group_spirit_reservations,
        ),
        (
            "full_dps_skills",
            &build.full_dps_skills,
            &shown.full_dps_skills,
        ),
        ("skill_choices", &build.skill_choices, &shown.skill_choices),
        (
            "full_dps_parts",
            &build.full_dps_parts,
            &shown.full_dps_parts,
        ),
        ("skill", &build.skill, &shown.skill),
        ("minion_skill", &build.minion_skill, &shown.minion_skill),
        ("party_exports", &build.party_exports, &shown.party_exports),
        ("calc_warnings", &build.calc_warnings, &shown.calc_warnings),
    ];
    for (name, build, shown) in fields {
        // `Debug` shows every value, and a NaN equals itself.
        if format!("{build:?}") != format!("{shown:?}") {
            differences.push(format!("{name} differs"));
        }
    }
    differences
}

/// Adds the keys whose values differ. `shown` can have the keys of `added` that `build` lacks.
fn map_differences<T: Debug>(
    differences: &mut Vec<String>,
    (build, shown): (&BTreeMap<String, T>, &BTreeMap<String, T>),
    same: impl Fn(&T, &T) -> bool,
    added: impl Fn(&str) -> bool,
) {
    let keys: BTreeSet<&String> = build.keys().chain(shown.keys()).collect();
    for key in keys {
        match (build.get(key), shown.get(key)) {
            (Some(a), Some(b)) if same(a, b) => {}
            (None, Some(_)) if added(key) => {}
            (a, b) => differences.push(format!("{key}: {a:?} -> {b:?}")),
        }
    }
}

#[cfg(test)]
mod tests {
    use pob_build::UnifiedCalcOutput;
    use pob_core::Game;
    use pob_core::breakdown::CalcBreakdown;

    use super::differences;

    fn output() -> UnifiedCalcOutput {
        let mut output = UnifiedCalcOutput::empty(Game::Poe2);
        output.stats.insert("Life".to_owned(), 100.0);
        output.stats.insert("ManaRegen".to_owned(), f64::NAN);
        output.flags.insert("ChaosInoculation".to_owned(), false);
        output.strings.insert("Name".to_owned(), "Arc".to_owned());
        output
    }

    #[test]
    fn breakdowns_and_the_lists_of_the_shown_build_are_no_differences() {
        let build = output();
        let mut shown = output();
        shown
            .breakdowns
            .set_breakdown("Life", CalcBreakdown::default());
        shown
            .strings
            .insert("ManaCostWarningList".to_owned(), "Arc".to_owned());
        shown
            .flags
            .insert("EnergyShieldProtectsMana".to_owned(), true);
        assert_eq!(differences(&build, &shown), [] as [String; 0]);
    }

    #[test]
    fn every_changed_value_is_a_difference() {
        let build = output();
        let mut shown = output();
        shown.stats.insert("Life".to_owned(), 101.0);
        shown.stats.remove("ManaRegen");
        shown.stats.insert("Evasion".to_owned(), 5.0);
        shown.flags.insert("ChaosInoculation".to_owned(), true);
        shown.strings.insert("Name".to_owned(), "Spark".to_owned());
        shown.weapon_set = 2;
        assert_eq!(
            differences(&build, &shown),
            [
                "Evasion: None -> Some(5.0)",
                "Life: Some(100.0) -> Some(101.0)",
                "ManaRegen: Some(NaN) -> None",
                "ChaosInoculation: Some(false) -> Some(true)",
                "Name: Some(\"Arc\") -> Some(\"Spark\")",
                "weapon_set differs",
            ]
        );
        // A value of `build` that `shown` lacks differs, also when it has the name of a list.
        let mut listed = output();
        listed
            .strings
            .insert("ManaCostWarningList".to_owned(), "Arc".to_owned());
        assert_eq!(
            differences(&listed, &output()),
            ["ManaCostWarningList: Some(\"Arc\") -> None"]
        );
    }
}
