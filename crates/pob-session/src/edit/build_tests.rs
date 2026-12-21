//! Character details and starting a build.

use pob_build::{ClassPick, GemPick, find_class};
use pob_core::Game;

use crate::tests::{loaded_state, select_class};

type TestResult = Result<(), Box<dyn std::error::Error>>;

#[test]
fn desktop_header_and_main_skill_edits_return_updated_view() -> TestResult {
    let state = loaded_state()?;
    let view = state.build_view()?.ok_or("missing build view")?;
    let berserker = find_class(&view.classes, "Marauder", Some("Berserker"))?;
    let view = select_class(&state, berserker)?;
    assert_eq!(view.class, Some(berserker));
    assert_eq!(view.ascend_class_name.as_deref(), Some("Berserker"));
    let view = state.set_build_header(Some(85), Some("Oak".to_owned()))?;
    assert_eq!(view.level, 85);
    assert_eq!(view.class, Some(berserker));
    assert_eq!(view.bandit.as_deref(), Some("Oak"));
    assert_eq!(view.main_socket_group, 1);

    let with_group =
        state.add_skill_group(Some("Secondary".to_owned()), Some("Helmet".to_owned()))?;
    assert_eq!(with_group.skills.len(), 2);
    assert!(!with_group.skills[1].include_in_full_dps);

    let full_dps = state.set_skill_group_full_dps(1, true)?;
    assert!(full_dps.skills[1].include_in_full_dps);

    let with_gem = state.add_gem(1, &GemPick::named("Vitality"))?;
    assert_eq!(with_gem.skills[1].gems[0].name_spec, "Vitality");

    let switched_main = state.set_main_socket_group(2)?;
    assert_eq!(switched_main.main_socket_group, 2);

    let removed = state.remove_skill_group(0)?;
    assert_eq!(removed.skills.len(), 1);
    assert_eq!(removed.main_socket_group, 1);
    Ok(())
}

#[test]
fn a_class_change_rejects_an_unknown_class_without_bricking_build() -> TestResult {
    let state = loaded_state()?;
    let unknown = ClassPick {
        class_id: 99,
        ascend_class_id: 0,
    };
    assert!(select_class(&state, unknown).is_err());

    let view = state.build_view()?.ok_or("missing build view")?;
    assert_eq!(view.class_name.as_deref(), Some("Marauder"));
    assert!(view.evaluated);
    Ok(())
}

#[test]
fn desktop_character_choices_update_view_stats_and_history() -> TestResult {
    let state = loaded_state()?;
    let stat = |view: &crate::views::BuildView, name: &str| view.stats.get(name).copied();
    let base = state.set_character_choices(Some("None"), Some("None"), Some("None"))?;
    assert!(state.set_character_choices(None, None, None).is_err());

    let oak = state.set_character_choices(Some("Oak"), Some("Lunaris"), Some("Gruthkul"))?;
    assert_eq!(oak.bandit.as_deref(), Some("Oak"));
    assert_eq!(oak.pantheon_major.as_deref(), Some("Lunaris"));
    assert_eq!(oak.pantheon_minor.as_deref(), Some("Gruthkul"));
    assert!(stat(&oak, "Life") > stat(&base, "Life"));

    let kraityn = state.set_character_choices(Some("Kraityn"), None, None)?;
    assert!(stat(&kraityn, "MovementSpeedMod") > stat(&base, "MovementSpeedMod"));
    assert_eq!(kraityn.pantheon_major.as_deref(), Some("Lunaris"));
    assert_eq!(kraityn.pantheon_minor.as_deref(), Some("Gruthkul"));

    let alira = state.set_character_choices(Some("Alira"), Some("None"), None)?;
    assert!(stat(&alira, "FireResist") > stat(&base, "FireResist"));
    assert_eq!(alira.pantheon_major, None);
    assert_eq!(alira.pantheon_minor.as_deref(), Some("Gruthkul"));

    let undone = state.undo_build()?;
    assert_eq!(undone.bandit.as_deref(), Some("Kraityn"));
    assert_eq!(undone.pantheon_major.as_deref(), Some("Lunaris"));
    let redone = state.redo_build()?;
    assert_eq!(redone.bandit.as_deref(), Some("Alira"));
    assert_eq!(redone.pantheon_major, None);
    Ok(())
}

#[test]
fn desktop_character_choices_reject_unknown_values() -> TestResult {
    let state = loaded_state()?;
    let before = state.build_view()?.ok_or("missing build view")?;
    assert!(
        state
            .set_character_choices(Some("Bob"), None, None)
            .is_err()
    );
    assert!(
        state
            .set_character_choices(None, Some("Yugul"), None)
            .is_err()
    );
    let after = state.build_view()?.ok_or("missing build view")?;
    assert_eq!(after, before);
    assert!(!after.session.can_undo);
    Ok(())
}

#[test]
fn desktop_new_build_starts_clean_build_for_each_game() -> TestResult {
    let state = loaded_state()?;
    let poe1 = state.new_build(Game::Poe1)?;
    assert_eq!(poe1.class_name.as_deref(), Some("Marauder"));
    assert_eq!(poe1.level, 1);
    assert_eq!(poe1.allocated_nodes, vec![1], "only the class start node");
    assert!(poe1.skills.is_empty() && poe1.items.is_empty());
    assert!(poe1.evaluated);

    let poe2 = state.new_build(Game::Poe2)?;
    assert_eq!(poe2.class_name.as_deref(), Some("Warrior"));
    assert!(!poe2.evaluated);
    assert_eq!(state.status()?.session_status.active_game, Game::Poe2);
    let exported = state.export_build()?;
    assert!(exported.xml.starts_with("<PathOfBuilding2"));
    Ok(())
}
