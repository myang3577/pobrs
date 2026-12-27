//! Tests for the filter groups of a search for similar builds.

use super::similar_filters_tests::{main_skill, names, skill};
use super::{FilterGroup, SimilarBuildFilters};

fn candidates() -> SimilarBuildFilters {
    SimilarBuildFilters {
        classes: names(&["Juggernaut"]),
        skills: vec![
            main_skill("Cleave", &["Brutality Support", "Fortify Support"]),
            skill("Leap Slam", &["Faster Attacks Support", "Fortify Support"]),
            skill("Blood Rage", &[]),
        ],
        keystones: Vec::new(),
        uniques: names(&["Kaom's Heart", "Headhunter"]),
    }
}

/// The checked skills with their checked supports.
fn checked(selection: &SimilarBuildFilters) -> Vec<(&str, Vec<&str>)> {
    selection
        .skills
        .iter()
        .map(|skill| {
            let supports = skill.supports.iter().map(String::as_str).collect();
            (skill.name.as_str(), supports)
        })
        .collect()
}

#[test]
fn groups_show_in_dialog_order_with_their_names() {
    let filters = candidates();
    let groups: Vec<(&str, usize)> = FilterGroup::ALL
        .iter()
        .map(|&group| (group.title(), filters.names(group).len()))
        .collect();
    assert_eq!(
        groups,
        [
            ("Class/Ascendancy", 1),
            ("Keystones", 0),
            ("Unique items", 2)
        ]
    );
}

#[test]
fn checking_a_name_keeps_the_order_of_the_candidates() {
    let candidates = candidates();
    let mut selection = candidates.default_selection();
    let uniques = FilterGroup::Uniques;
    selection.set_checked(&candidates, (uniques, "Headhunter"), true);
    selection.set_checked(&candidates, (uniques, "Kaom's Heart"), true);
    assert_eq!(selection.uniques, names(&["Kaom's Heart", "Headhunter"]));

    selection.set_checked(&candidates, (uniques, "Kaom's Heart"), false);
    selection.set_checked(&candidates, (FilterGroup::Classes, "Juggernaut"), false);
    assert_eq!(selection.uniques, names(&["Headhunter"]));
    assert_eq!(selection.classes, Vec::<String>::new());
}

#[test]
fn a_support_is_checked_only_for_its_skill_and_checks_the_skill() {
    let candidates = candidates();
    let mut selection = candidates.default_selection();
    selection.set_support_checked(&candidates, ("Leap Slam", "Fortify Support"), true);
    assert_eq!(
        checked(&selection),
        [("Cleave", vec![]), ("Leap Slam", vec!["Fortify Support"])]
    );
    assert!(selection.has_support("Leap Slam", "Fortify Support"));
    assert!(!selection.has_support("Cleave", "Fortify Support"));

    selection.set_support_checked(&candidates, ("Leap Slam", "Faster Attacks Support"), true);
    selection.set_support_checked(&candidates, ("Leap Slam", "Fortify Support"), false);
    assert_eq!(
        checked(&selection),
        [
            ("Cleave", vec![]),
            ("Leap Slam", vec!["Faster Attacks Support"])
        ]
    );
}

#[test]
fn an_unchecked_skill_has_no_checked_supports() {
    let candidates = candidates();
    let mut selection = candidates.default_selection();
    selection.set_support_checked(&candidates, ("Cleave", "Brutality Support"), true);
    selection.set_skill_checked(&candidates, "Blood Rage", true);
    selection.set_skill_checked(&candidates, "Cleave", false);
    assert_eq!(checked(&selection), [("Blood Rage", vec![])]);

    selection.set_support_checked(&candidates, ("Cleave", "Brutality Support"), false);
    assert_eq!(checked(&selection), [("Blood Rage", vec![])]);
    selection.set_skill_checked(&candidates, "Cleave", true);
    assert_eq!(
        checked(&selection),
        [("Cleave", vec![]), ("Blood Rage", vec![])]
    );
}
