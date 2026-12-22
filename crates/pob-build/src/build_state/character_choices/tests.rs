//! Tests for the bandit and pantheon choices.

use pob_core::build_xml::ConfigInput;

use crate::build_state::BuildState;
use crate::tests::edit::{doc, state_with};
use crate::{BuildError, evaluate_build, tests};
use pob_core::Game;

type TestResult = Result<(), Box<dyn std::error::Error>>;

const POE1_BUILD: &str = r#"<PathOfBuilding>
  <Build level="30" className="Marauder" mainSocketGroup="1" bandit="Alira"/>
  <Tree activeSpec="1"><Spec classId="1" nodes="1"/></Tree>
  <Config activeConfigSet="1">
    <ConfigSet id="1">
      <Input name="bandit" string="Alira"/>
      <Input name="pantheonMajorGod" string="None"/>
    </ConfigSet>
  </Config>
</PathOfBuilding>"#;

const POE2_BUILD: &str = r#"<PathOfBuilding2><Build level="10" className="Sorceress"/>
<Tree activeSpec="1"><Spec classId="1" nodes="1"/></Tree></PathOfBuilding2>"#;

/// The `PoE` 1 build with the fixture game data, whose pantheon gods have the ids that builds save.
fn poe1_state() -> Result<BuildState, Box<dyn std::error::Error>> {
    let mut state = state_with(POE1_BUILD)?;
    state.load_game_data(tests::game_data(Game::Poe1)?);
    Ok(state)
}

fn stat(state: &BuildState, name: &str) -> Result<f64, Box<dyn std::error::Error>> {
    let doc = doc(state)?;
    let game_data = state.game_data(Game::Poe1).ok_or("missing game data")?;
    Ok(evaluate_build(doc, game_data)?
        .stat(name)
        .ok_or("missing stat")?)
}

#[test]
fn sets_choices_in_meta_and_config_and_clears_with_none() -> TestResult {
    let mut state = poe1_state()?;
    state.set_character_choices(Some("Oak"), Some("Lunaris"), Some("Gruthkul"))?;
    let build = doc(&state)?;
    assert_eq!(build.meta.bandit.as_deref(), Some("Oak"));
    assert_eq!(build.meta.pantheon_major_god.as_deref(), Some("Lunaris"));
    assert_eq!(build.meta.pantheon_minor_god.as_deref(), Some("Gruthkul"));
    assert_eq!(
        build.config_sets[0].inputs[0],
        ConfigInput::Text {
            name: "bandit".to_owned(),
            value: "Oak".to_owned(),
        }
    );
    assert_eq!(
        build.config_sets[0].inputs[1],
        ConfigInput::Text {
            name: "pantheonMajorGod".to_owned(),
            value: "Lunaris".to_owned(),
        }
    );

    // Clearing bandit and minor god with "None"/"" preserves major god when omitted.
    state.set_character_choices(Some("None"), None, Some(""))?;
    let build = doc(&state)?;
    assert_eq!(build.meta.bandit, None);
    assert_eq!(build.meta.pantheon_major_god.as_deref(), Some("Lunaris"));
    assert_eq!(build.meta.pantheon_minor_god, None);
    assert_eq!(
        build.config_sets[0].inputs[0],
        ConfigInput::Text {
            name: "bandit".to_owned(),
            value: "None".to_owned(),
        }
    );
    assert_eq!(
        build.config_sets[0].inputs[1],
        ConfigInput::Text {
            name: "pantheonMajorGod".to_owned(),
            value: "Lunaris".to_owned(),
        }
    );

    // Partial updates preserve the other choices without clobbering.
    state.set_character_choices(Some("Alira"), None, None)?;
    state.set_character_choices(None, None, Some("Ryslatha"))?;
    let build = doc(&state)?;
    assert_eq!(build.meta.bandit.as_deref(), Some("Alira"));
    assert_eq!(build.meta.pantheon_major_god.as_deref(), Some("Lunaris"));
    assert_eq!(build.meta.pantheon_minor_god.as_deref(), Some("Ryslatha"));

    state.set_character_choices(None, Some("None"), None)?;
    let build = doc(&state)?;
    assert_eq!(build.meta.pantheon_major_god, None);
    assert_eq!(build.meta.bandit.as_deref(), Some("Alira"));
    assert_eq!(build.meta.pantheon_minor_god.as_deref(), Some("Ryslatha"));
    Ok(())
}

#[test]
fn rejects_unknown_values_without_changing_the_build() -> TestResult {
    let mut state = poe1_state()?;
    let before = doc(&state)?.clone();
    for (bandit, major, minor) in [
        (None, None, None),
        (Some("Bob"), None, None),
        (Some("Eramir"), None, None),
        (None, Some("Gruthkul"), None),
        (None, None, Some("Lunaris")),
        (None, Some("Soul of Lunaris"), None),
    ] {
        assert!(matches!(
            state.set_character_choices(bandit, major, minor),
            Err(BuildError::InvalidInput(_))
        ));
    }
    assert_eq!(doc(&state)?, &before);
    assert!(!state.can_undo());
    Ok(())
}

#[test]
fn accepts_the_gods_of_the_game_data() -> TestResult {
    let mut state = state_with(POE1_BUILD)?;
    assert!(matches!(
        state.set_character_choices(None, Some("Lunaris"), None),
        Err(BuildError::GameDataNotLoaded(Game::Poe1))
    ));
    let mut data = tests::game_data(Game::Poe1)?;
    let mut god = data
        .data
        .pantheon("Lunaris")
        .ok_or("missing Lunaris")?
        .clone();
    god.id = "Testgod".to_owned();
    data.data.pantheons.retain(|god| god.id != "Lunaris");
    data.data.pantheons.push(god);
    state.load_game_data(data);
    assert!(matches!(
        state.set_character_choices(None, Some("Lunaris"), None),
        Err(BuildError::InvalidInput(_))
    ));
    state.set_character_choices(None, Some("Testgod"), None)?;
    assert_eq!(
        doc(&state)?.meta.pantheon_major_god.as_deref(),
        Some("Testgod")
    );
    Ok(())
}

#[test]
fn saved_god_ids_round_trip() -> TestResult {
    let mut state = poe1_state()?;
    state.set_character_choices(None, Some("TheBrineKing"), Some("Shakari"))?;
    let mut reloaded = state_with(&state.export_build_xml()?)?;
    reloaded.load_game_data(tests::game_data(Game::Poe1)?);
    let build = doc(&reloaded)?;
    assert_eq!(
        build.meta.pantheon_major_god.as_deref(),
        Some("TheBrineKing")
    );
    assert_eq!(build.meta.pantheon_minor_god.as_deref(), Some("Shakari"));
    reloaded.set_character_choices(None, Some("Arakaali"), Some("Abberath"))?;
    Ok(())
}

#[test]
fn rejects_poe2_builds() -> TestResult {
    let mut state = state_with(POE2_BUILD)?;
    assert!(matches!(
        state.set_character_choices(Some("Oak"), None, None),
        Err(BuildError::InvalidInput(_))
    ));
    Ok(())
}

#[test]
fn undoes_and_redoes_choices() -> TestResult {
    let mut state = poe1_state()?;
    state.set_character_choices(Some("Kraityn"), Some("Solaris"), Some("Yugul"))?;
    assert!(state.can_undo());

    state.undo()?;
    let build = doc(&state)?;
    assert_eq!(build.meta.bandit.as_deref(), Some("Alira"));
    assert_eq!(build.meta.pantheon_major_god, None);

    state.redo()?;
    let build = doc(&state)?;
    assert_eq!(build.meta.bandit.as_deref(), Some("Kraityn"));
    assert_eq!(build.meta.pantheon_major_god.as_deref(), Some("Solaris"));
    assert_eq!(build.meta.pantheon_minor_god.as_deref(), Some("Yugul"));
    Ok(())
}

#[test]
fn bandit_choice_changes_stats() -> TestResult {
    let mut state = poe1_state()?;
    state.set_character_choices(Some("None"), None, None)?;
    let kill_all_life = stat(&state, "Life")?;
    let kill_all_speed = stat(&state, "MovementSpeedMod")?;
    let kill_all_fire = stat(&state, "FireResist")?;

    state.set_character_choices(Some("Oak"), None, None)?;
    assert!(stat(&state, "Life")? > kill_all_life);
    state.set_character_choices(Some("Kraityn"), None, None)?;
    assert!(stat(&state, "MovementSpeedMod")? > kill_all_speed);
    state.set_character_choices(Some("Alira"), None, None)?;
    assert!(stat(&state, "FireResist")? > kill_all_fire);
    Ok(())
}
