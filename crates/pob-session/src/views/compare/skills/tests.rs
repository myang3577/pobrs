//! Tests of the group matching, the gem texts, and the support highlight of the Skills view.

use pob_build::GroupGemStates;
use pob_core::Game;
use pob_core::skills::gem_state::{ActiveSkillEffects, SkillEffect};

use super::{GemEntry, GemStatus, group_heading, group_pairs, level_text, support_highlight};
use crate::views::skill_views::{GemView, SkillGroupView, test_gem, test_skill_group};

fn gem(name: &str, is_support: bool) -> GemView {
    test_gem(name, "str", is_support)
}

fn group(names: &[&str], imbued: Option<&str>) -> SkillGroupView {
    let gems = names
        .iter()
        .map(|name| gem(name, name.ends_with("Support")))
        .collect();
    let mut group = test_skill_group(None, None, gems);
    group.imbued_support = imbued.map(str::to_owned);
    group
}

fn shown(entries: &[GemEntry]) -> Vec<String> {
    entries
        .iter()
        .map(|entry| {
            let status = match entry.status {
                GemStatus::Common => "common",
                GemStatus::Additional => "additional",
                GemStatus::Missing => "missing",
            };
            format!("{status}:{}", entry.name)
        })
        .collect()
}

#[test]
fn pairs_the_most_similar_groups_first_and_lists_the_rest_alone() {
    let primary = [
        group(&["Cleave", "Ruthless"], None),
        group(&["Blood Rage"], None),
        group(&["Haste"], None),
    ];
    let compared = [
        group(&["Blood Rage"], None),
        group(&["Cleave", "Brutality"], None),
        group(&["Grace"], None),
    ];
    let pairs = group_pairs(&primary, &compared);
    let indices: Vec<_> = pairs
        .iter()
        .map(|pair| (pair.primary_index, pair.compared_index))
        .collect();
    assert_eq!(
        indices,
        [
            (Some(1), Some(0)),
            (Some(0), Some(1)),
            (Some(2), None),
            (None, Some(2))
        ]
    );
    assert_eq!(
        (
            shown(&pairs[1].primary_gems),
            shown(&pairs[1].compared_gems)
        ),
        (
            vec![
                "common:Cleave".to_owned(),
                "additional:Ruthless".to_owned(),
                "missing:Brutality".to_owned()
            ],
            vec![
                "common:Cleave".to_owned(),
                "additional:Brutality".to_owned(),
                "missing:Ruthless".to_owned()
            ]
        )
    );
    assert_eq!(shown(&pairs[2].primary_gems), ["additional:Haste"]);
    assert_eq!(pairs[2].compared_gems, []);
}

#[test]
fn counts_the_imbued_support_of_a_group_as_a_gem() {
    let pairs = group_pairs(
        &[group(&["Cleave"], Some("Fortify"))],
        &[group(&["Cleave", "Fortify"], None)],
    );
    let primary: Vec<_> = pairs.iter().map(|pair| shown(&pair.primary_gems)).collect();
    assert_eq!(primary, [["common:Cleave", "common:Fortify"]]);
}

#[test]
fn headings_and_levels_follow_the_game() {
    let mut helmet = group(&["Cleave"], None);
    helmet.display_label = "Vaal Fireball, Arc".to_owned();
    helmet.slot = Some("Helmet".to_owned());
    assert_eq!(group_heading(&helmet), "Vaal Fireball, Arc (Helmet)");
    helmet.slot = None;
    assert_eq!(group_heading(&helmet), "Vaal Fireball, Arc");

    let support = gem("Melee Physical Damage", true);
    assert_eq!(level_text(&support, Game::Poe1), " 20/0");
    assert_eq!(level_text(&support, Game::Poe2), " 0");
    assert_eq!(level_text(&gem("Cleave", false), Game::Poe2), " 20/0");
}

fn effect(gem: Option<usize>) -> SkillEffect {
    SkillEffect {
        name: String::new(),
        color: None,
        gem,
        base_level: 1,
        level: 1,
        base_quality: 0,
        quality: 0,
    }
}

/// Fireball, Added Fire, and Arc. The support applies to Fireball only.
fn highlight_fixture() -> (Vec<GemView>, Vec<GemEntry>, GroupGemStates) {
    let gems = vec![
        gem("Fireball", false),
        gem("Added Fire", true),
        gem("Arc", false),
    ];
    let entries = gems
        .iter()
        .enumerate()
        .map(|(index, gem)| GemEntry {
            name: gem.name_spec.clone(),
            status: GemStatus::Common,
            gem: Some(index),
        })
        .collect();
    let states = GroupGemStates {
        gems: Vec::new(),
        active_skills: vec![
            ActiveSkillEffects {
                effects: vec![effect(Some(0)), effect(Some(1))],
                minion: None,
            },
            ActiveSkillEffects {
                effects: vec![effect(Some(2))],
                minion: None,
            },
        ],
        ..GroupGemStates::default()
    };
    (gems, entries, states)
}

#[test]
fn highlights_the_active_gems_of_a_support_and_the_supports_of_an_active_gem() {
    let (gems, entries, states) = highlight_fixture();
    assert_eq!(support_highlight(&entries, &gems, &states, 1), [1, 0]);
    assert_eq!(support_highlight(&entries, &gems, &states, 0), [0, 1]);
    assert_eq!(
        support_highlight(&entries, &gems, &states, 2),
        Vec::<usize>::new()
    );
}

#[test]
fn lets_the_imbued_support_support_each_active_gem() {
    let (gems, mut entries, states) = highlight_fixture();
    entries.push(GemEntry {
        name: "Imbued".to_owned(),
        status: GemStatus::Common,
        gem: None,
    });
    assert_eq!(support_highlight(&entries, &gems, &states, 3), [3, 0, 2]);
}
