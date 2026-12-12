//! Every corpus build and every edited copy of one has the files of upstream, and the rules that
//! the copies check.

use std::fs;

use super::{Case, TestResult, check_active, check_all, fixture_dir, fixtures_dir};

/// Edited copies whose files differ from upstream for a reason outside the export, with the key
/// of the files that differs.
const GAPS: [(&str, &str, &str); 4] = [
    // Upstream limits the level of a gem to its levels on load (`calcLib.validateGemLevel`).
    ("xaCkR1jc6SCN", "suplvl", "skills"),
    ("b-PE53yEnGTe", "suplvl", "skills"),
    // The level of the default attack of the other weapon set after the import.
    ("FxGea2RhOoqd", "activelast", "skills"),
    // Upstream does not keep two allocated nodes of the last spec after the load.
    ("qc817HhnYp_D", "activelast", "passives"),
];

/// The edited copy `edit` of the corpus build `build`.
fn variation(build: &str, edit: &str) -> Case {
    let gap = GAPS.iter().find(|(b, e, _)| *b == build && *e == edit);
    Case {
        name: format!("{build} {edit}"),
        dir: fixture_dir(build).join("variations").join(edit),
        build_dir: fixture_dir(build),
        skipped_keys: gap.map_or(&[], |(_, _, key)| std::slice::from_ref(key)),
    }
}

#[test]
fn every_corpus_build_and_edited_copy_has_the_files_of_upstream() -> TestResult {
    let mut checked = 0;
    for entry in fs::read_dir(fixtures_dir())? {
        let build = entry?.file_name().to_string_lossy().into_owned();
        check_all(&Case::build(&build))?;
        checked += 1;
        let Ok(edits) = fs::read_dir(fixture_dir(&build).join("variations")) else {
            continue;
        };
        for edit in edits {
            check_all(&variation(&build, &edit?.file_name().to_string_lossy()))?;
            checked += 1;
        }
    }
    assert_eq!(checked, 19 + 30);
    Ok(())
}

/// A bare default attack of the swap weapon is not in the file. The Skills tab lists no skills
/// of a group of the other weapon set unless the calculation builds that set
/// (`CalcSetup.lua:2480-2484` and `:2535-2546`).
#[test]
fn the_default_attack_of_the_other_weapon_set_is_not_in_the_file() -> TestResult {
    check_active(&Case::build("_H6Mh7y49_md"))
}

/// Groups of the other weapon set are in the file when another group makes the calculation build
/// that set.
#[test]
fn groups_of_the_other_weapon_set_are_in_the_file_when_the_set_is_built() -> TestResult {
    check_active(&Case::build("xaCkR1jc6SCN"))
}

/// A main active skill after the skills of its group selects the last skill in the active skill
/// set (`CalcSetup.lua:2450-2452`), and drops the group in another set.
#[test]
fn a_main_active_skill_out_of_range_is_limited_in_the_active_set() -> TestResult {
    check_all(&variation("as6dah_NbMuq", "gemoff"))?;
    check_all(&variation("qc817HhnYp_D", "main2"))
}

/// A line that parses rolls with the default roll when it has none (`Item.lua:1367`).
#[test]
fn a_ranged_line_without_a_roll_has_the_default_roll() -> TestResult {
    check_active(&variation("qc817HhnYp_D", "activelast"))
}

/// An item whose runes are not rebuilt keeps no bonded lines (`Item.lua:1153-1156`), and its
/// rune lines show the effect of socketed items (`ApplySocketedRuneDisplayScalars`).
#[test]
fn bonded_lines_of_an_item_that_is_not_rebuilt_are_not_in_the_file() -> TestResult {
    check_all(&Case::build("1oMAVH1Zttgz"))
}

/// A modifier that the item text wraps over two lines keeps the line break (`Item.lua:1266`).
#[test]
fn a_two_line_modifier_keeps_its_line_break() -> TestResult {
    check_all(&Case::build("b-PE53yEnGTe"))
}
