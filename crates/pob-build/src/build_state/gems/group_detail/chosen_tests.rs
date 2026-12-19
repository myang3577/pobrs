//! Tests for choosing the gem of a gem slot.

use pob_core::build_xml::{DefaultGemLevel, GemOptions, SkillCount};

use super::super::GemPick;
use super::super::edits_tests::calc_state;
use crate::BuildError;
use crate::build_state::edit::active_skill_set_ref;

type TestResult = Result<(), Box<dyn std::error::Error>>;

const GROUP: &str = r#"<Skill enabled="true" includeInFullDPS="true" mainActiveSkill="1">
  <Gem nameSpec="Firebolt" skillId="Firebolt" level="3" quality="7" count="2" enabled="false"/>
</Skill>"#;

fn big_bolt() -> GemPick<'static> {
    GemPick {
        name: "BigBolt",
        gem_id: Some("Gems/BigBolt"),
        skill_id: None,
    }
}

#[test]
fn a_replaced_gem_keeps_its_settings_and_takes_the_default_level() -> TestResult {
    let mut state = calc_state(GROUP)?;
    state.replace_gem(0, 0, &big_bolt())?;
    let doc = state.active_build_ref()?;
    let gem = &active_skill_set_ref(doc).ok_or("no set")?.groups[0].gems[0];
    assert_eq!(gem.name_spec, "BigBolt");
    assert_eq!(
        (gem.gem_id.as_deref(), gem.skill_id.as_deref()),
        (Some("Gems/BigBolt"), Some("BigBolt"))
    );
    assert_eq!((gem.level, gem.quality), (Some(20), Some(7)));
    assert_eq!((gem.count, gem.enabled), (SkillCount::from(2), false));
    assert!(state.can_undo());
    Ok(())
}

#[test]
fn replacing_a_gem_with_itself_is_no_edit() -> TestResult {
    let mut state = calc_state(GROUP)?;
    state.replace_gem(0, 0, &big_bolt())?;
    let edited = state.active_build_ref()?.clone();
    state.replace_gem(0, 0, &big_bolt())?;
    assert_eq!(state.active_build_ref()?, &edited);
    state.undo()?;
    let doc = state.active_build_ref()?;
    let gem = &active_skill_set_ref(doc).ok_or("no set")?.groups[0].gems[0];
    assert_eq!(
        gem.name_spec, "Firebolt",
        "one undo step goes back to Firebolt"
    );
    Ok(())
}

#[test]
fn rejects_an_unknown_gem_or_a_missing_gem() -> TestResult {
    let mut state = calc_state(GROUP)?;
    assert!(matches!(
        state.replace_gem(0, 0, &GemPick::named("Unknown")),
        Err(BuildError::InvalidInput(_))
    ));
    for (group, gem) in [(0, 1), (1, 0)] {
        assert!(matches!(
            state.replace_gem(group, gem, &big_bolt()),
            Err(BuildError::NotFound(_))
        ));
    }
    assert!(!state.can_undo());
    Ok(())
}

#[test]
fn a_chosen_gem_takes_the_level_of_the_gem_options() -> TestResult {
    let mut state = calc_state(GROUP)?;
    assert_eq!(state.chosen_gem_level("Gems/BigBolt")?, 20);
    state.set_gem_options(GemOptions {
        default_gem_level: DefaultGemLevel::LevelOne,
        ..GemOptions::default()
    })?;
    assert_eq!(state.chosen_gem_level("Gems/BigBolt")?, 1);
    state.replace_gem(0, 0, &big_bolt())?;
    let doc = state.active_build_ref()?;
    let gem = &active_skill_set_ref(doc).ok_or("no set")?.groups[0].gems[0];
    assert_eq!(gem.level, Some(1), "the edit takes the same level");
    assert!(matches!(
        state.chosen_gem_level("Gems/Unknown"),
        Err(BuildError::InvalidInput(_))
    ));
    Ok(())
}
