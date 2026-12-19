//! Tests for the filter groups of a search for similar builds.

use super::{FilterGroup, SimilarBuildFilters};

fn names(names: &[&str]) -> Vec<String> {
    names.iter().map(|&name| name.to_owned()).collect()
}

fn candidates() -> SimilarBuildFilters {
    SimilarBuildFilters {
        classes: names(&["Juggernaut"]),
        main_skill: Some("Cleave".to_owned()),
        skills: names(&["Blood Rage", "Leap Slam"]),
        supports: names(&[
            "Brutality Support",
            "Melee Physical Damage Support",
            "Fortify Support",
        ]),
        keystones: Vec::new(),
        uniques: names(&["Kaom's Heart"]),
    }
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
            ("Main skill", 1),
            ("Other skills", 2),
            ("Supports", 3),
            ("Keystones", 0),
            ("Unique items", 1),
        ]
    );
    let without_main = SimilarBuildFilters {
        main_skill: None,
        ..filters
    };
    assert_eq!(
        without_main.names(FilterGroup::MainSkill),
        [] as [String; 0]
    );
}

#[test]
fn checking_a_name_keeps_the_order_of_the_candidates() {
    let candidates = candidates();
    let mut selection = candidates.default_selection();
    selection.set_checked(
        &candidates,
        (FilterGroup::Supports, "Fortify Support"),
        true,
    );
    selection.set_checked(
        &candidates,
        (FilterGroup::Supports, "Brutality Support"),
        true,
    );
    assert_eq!(
        selection.supports,
        names(&["Brutality Support", "Fortify Support"])
    );

    selection.set_checked(
        &candidates,
        (FilterGroup::Supports, "Brutality Support"),
        false,
    );
    selection.set_checked(&candidates, (FilterGroup::Classes, "Juggernaut"), false);
    assert_eq!(selection.supports, names(&["Fortify Support"]));
    assert_eq!(selection.classes, Vec::<String>::new());
}

#[test]
fn the_main_skill_is_checked_or_not() {
    let candidates = candidates();
    let mut selection = candidates.default_selection();
    selection.set_checked(&candidates, (FilterGroup::MainSkill, "Cleave"), false);
    assert_eq!(selection.main_skill, None);
    selection.set_checked(&candidates, (FilterGroup::MainSkill, "Cleave"), true);
    assert_eq!(selection.main_skill.as_deref(), Some("Cleave"));
}
