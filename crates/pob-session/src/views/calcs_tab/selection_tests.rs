use pob_build::GroupWeaponSets;
use pob_core::build_xml::SkillWeaponSets;
use pob_core::{CalcMode, Game};

use super::{
    CALC_MODES, CalcsOptions, CalcsSelection, clamped_group_index, socket_group_row_label,
};
use crate::tests::loaded_state;
use crate::views::BuildView;
use crate::views::skill_views::SkillGroupView;

type TestResult = Result<(), Box<dyn std::error::Error>>;

fn demo_build() -> Result<(BuildView, SkillGroupView), Box<dyn std::error::Error>> {
    let build = loaded_state()?.build_view()?.ok_or("missing build view")?;
    let main = build.skills.first().cloned().ok_or("missing demo group")?;
    Ok((build, main))
}

/// A group of one active skill `name`, made from the demo group.
fn group_from(
    base: &SkillGroupView,
    label: Option<&str>,
    name: &str,
    level: u32,
) -> SkillGroupView {
    let mut group = base.clone();
    group.label = label.map(str::to_owned);
    group.active_skills = vec![name.to_owned()];
    if let Some(gem) = group.gems.first_mut() {
        gem.name_spec = name.to_owned();
        gem.level = Some(level);
    }
    group.gems.truncate(1);
    group
}

fn with_groups(build: &BuildView, groups: Vec<SkillGroupView>) -> BuildView {
    BuildView {
        skills: groups,
        ..build.clone()
    }
}

#[test]
fn deleting_the_picked_group_drops_the_pick_instead_of_retargeting_the_next_group() -> TestResult {
    let (build, main) = demo_build()?;
    let group_b = group_from(&main, Some("Group B"), "Fireball", 20);
    let group_c = group_from(&main, Some("Group C"), "Arc", 20);
    let before = with_groups(&build, vec![main.clone(), group_b, group_c.clone()]);
    let picked = CalcsSelection::new(&before, 1).ok_or("missing group B")?;
    assert!(picked.is_valid(&before));
    assert!(!picked.is_valid(&with_groups(&build, vec![main, group_c])));
    Ok(())
}

#[test]
fn a_same_named_group_that_shifts_into_the_index_is_another_group() -> TestResult {
    let (build, main) = demo_build()?;
    let group_b = group_from(&main, None, "Fireball", 20);
    let group_c = group_from(&main, None, "Fireball", 1);
    let before = with_groups(&build, vec![main.clone(), group_b, group_c.clone()]);
    let picked = CalcsSelection::new(&before, 1).ok_or("missing group B")?;
    assert!(!picked.is_valid(&with_groups(&build, vec![main, group_c])));
    Ok(())
}

#[test]
fn a_minion_choice_that_renames_a_companion_keeps_the_pick() -> TestResult {
    let (build, main) = demo_build()?;
    let build = BuildView {
        game: Game::Poe2,
        ..build
    };
    let wolf = group_from(&main, None, "Companion: Wolf", 20);
    let boar = group_from(&main, None, "Companion: Boar", 20);
    let picked = CalcsSelection::new(&with_groups(&build, vec![main.clone(), wolf]), 1)
        .ok_or("missing companion group")?;
    assert_eq!(picked.group_index(), 1);
    assert!(picked.is_valid(&with_groups(&build, vec![main, boar])));
    Ok(())
}

#[test]
fn group_numbers_clamp_to_the_groups_of_the_build() -> TestResult {
    let (build, main) = demo_build()?;
    let two = with_groups(&build, vec![main.clone(), main]);
    assert_eq!(clamped_group_index(&two, 0), Some(0));
    assert_eq!(clamped_group_index(&two, 2), Some(1));
    assert_eq!(clamped_group_index(&two, 9), Some(1));
    assert_eq!(
        clamped_group_index(&with_groups(&build, Vec::new()), 1),
        None
    );
    assert!(CalcsSelection::new(&two, 2).is_none());
    Ok(())
}

#[test]
fn options_read_the_saved_state_and_make_the_calculation_target() -> TestResult {
    let (mut build, _) = demo_build()?;
    build.view_state.calcs.buff_mode = CalcMode::Combat;
    build.view_state.calcs.show_minion = true;
    let options = CalcsOptions::saved(&build);
    assert_eq!(
        options,
        CalcsOptions {
            mode: CalcMode::Combat,
            show_minion: true
        }
    );
    let target = options.target(Some(1));
    assert_eq!(
        (target.group_index, target.mode, target.show_minion),
        (Some(1), CalcMode::Combat, true)
    );
    let labels: Vec<_> = CALC_MODES.iter().map(|(_, label)| *label).collect();
    assert_eq!(labels, ["Unbuffed", "Buffed", "In Combat", "Effective DPS"]);
    Ok(())
}

fn weapon_group(base: &SkillGroupView, sets: [bool; 3]) -> SkillGroupView {
    let mut group = base.clone();
    group.weapon_sets = Some(GroupWeaponSets {
        sets: SkillWeaponSets {
            set1: sets[0],
            set2: sets[1],
            set3: sets[2],
        },
        count: 2,
        valid: [true, true, false],
        fixed: None,
    });
    group
}

#[test]
fn poe2_socket_group_label_names_the_weapon_sets() -> TestResult {
    let (_, main) = demo_build()?;
    let label = |sets: [bool; 3], count: u32| {
        socket_group_row_label(Game::Poe2, Some(&weapon_group(&main, sets)), count)
    };
    assert_eq!(label([true, false, false], 2), "Socket group: Set 1");
    assert_eq!(label([true, true, false], 2), "Socket group: Both");
    assert_eq!(label([true, true, true], 3), "Socket group: All");
    assert_eq!(label([false, true, true], 3), "Socket group: Sets 2, 3");
    assert_eq!(label([false, false, true], 2), "Socket group: Set 3");
    assert_eq!(
        socket_group_row_label(Game::Poe2, None, 2),
        "Socket group: Both"
    );
    assert_eq!(
        socket_group_row_label(Game::Poe1, Some(&main), 2),
        "Socket group"
    );
    Ok(())
}
