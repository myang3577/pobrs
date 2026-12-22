//! Tests of the edits of the Party tab.

use pob_core::Game;
use pob_core::build_xml::{BuildDocument, PartyBox, PartyDestination};

use crate::tests::game_data;
use crate::{BuildError, BuildState};

type TestResult = Result<(), Box<dyn std::error::Error>>;

/// What upstream exports for a support with Vitality: 50% increased maximum Life at 150% effect.
const SUPPORT: &str = r#"<PathOfBuilding><Party><ExportedBuffs name="Aura">Vitality
150
50|Skill:Vitality|Life|INC|-|-|type=GlobalEffect/effectType=Aura
---</ExportedBuffs><ExportedBuffs name="EnemyConditions">Condition:Blinded</ExportedBuffs></Party></PathOfBuilding>"#;

fn life(state: &BuildState) -> Result<f64, Box<dyn std::error::Error>> {
    let output = state.evaluate_active_build()?.ok_or("no calculation")?;
    Ok(output.stat("Life").ok_or("no Life")?)
}

fn new_state() -> Result<BuildState, Box<dyn std::error::Error>> {
    let mut state = BuildState::new();
    state.load_game_data(game_data(Game::Poe1)?);
    state.new_build(Game::Poe1)?;
    Ok(state)
}

#[test]
fn imported_party_buffs_change_the_calculation_and_survive_a_save() -> TestResult {
    let mut state = new_state()?;
    state.import_party(SUPPORT)?;
    let buffed = life(&state)?;

    let saved = BuildDocument::parse(&state.export_build_xml()?)?;
    assert_eq!(
        saved.party.text(PartyBox::Aura),
        state_party_text(&state, PartyBox::Aura)?
    );
    assert_eq!(
        saved.party.text(PartyBox::EnemyConditions),
        "Condition:Blinded"
    );
    let mut reloaded = BuildState::new();
    reloaded.load_game_data(game_data(Game::Poe1)?);
    reloaded.import_build(&state.export_build_xml()?)?;
    assert!((life(&reloaded)? - buffed).abs() < 1e-9);
    // 50% increased Life at 150% effect is 75% increased Life.
    state.clear_party()?;
    assert!((buffed / life(&state)? - 1.75).abs() < 0.01);
    Ok(())
}

fn state_party_text(state: &BuildState, b: PartyBox) -> Result<String, Box<dyn std::error::Error>> {
    Ok(state
        .active_build()
        .ok_or("no build")?
        .party
        .text(b)
        .to_owned())
}

#[test]
fn disabled_effects_keep_the_text_until_a_rebuild() -> TestResult {
    let mut state = new_state()?;
    state.import_party(SUPPORT)?;
    let buffed = life(&state)?;
    state.set_party_effects_enabled(false)?;
    let disabled = life(&state)?;
    assert!(state_party_text(&state, PartyBox::Aura)?.starts_with("Vitality"));
    state.set_party_effects_enabled(true)?;
    assert!((life(&state)? - buffed).abs() < 1e-9);
    state.clear_party()?;
    assert!((life(&state)? - disabled).abs() < 1e-9);
    assert!(disabled < buffed);
    Ok(())
}

#[test]
fn clear_and_destination_change_only_the_chosen_box() -> TestResult {
    let mut state = new_state()?;
    state.import_party(SUPPORT)?;
    state.set_party_destination(PartyDestination::Box(PartyBox::EnemyConditions))?;
    state.clear_party()?;
    assert_eq!(state_party_text(&state, PartyBox::EnemyConditions)?, "");
    assert!(state_party_text(&state, PartyBox::Aura)?.starts_with("Vitality"));
    state.undo()?;
    assert_eq!(
        state_party_text(&state, PartyBox::EnemyConditions)?,
        "Condition:Blinded"
    );
    Ok(())
}

#[test]
fn an_edited_box_changes_the_calculation() -> TestResult {
    let mut state = new_state()?;
    state.set_party_append(true)?;
    let base = life(&state)?;
    let text =
        "Vitality\n100\n50|Skill:Vitality|Life|INC|-|-|type=GlobalEffect/effectType=Aura\n---";
    state.set_party_text(PartyBox::Aura, text.to_owned())?;
    assert!(life(&state)? > base * 1.4);
    Ok(())
}

#[test]
fn a_build_of_the_other_game_is_not_imported() -> TestResult {
    let mut state = new_state()?;
    let poe2 = SUPPORT.replace("PathOfBuilding>", "PathOfBuilding2>");
    assert!(matches!(
        state.import_party(&poe2),
        Err(BuildError::InvalidInput(text))
            if text == "'PathOfBuilding' root element missing"
    ));
    assert_eq!(state_party_text(&state, PartyBox::Aura)?, "");
    Ok(())
}

#[test]
fn a_build_planner_file_is_not_imported() -> TestResult {
    let mut state = new_state()?;
    assert!(matches!(
        state.import_party(r#"{"passives": []}"#),
        Err(BuildError::InvalidInput(text)) if text.contains("build planner file")
    ));
    Ok(())
}

#[test]
fn a_poe2_party_import_error_has_the_text_of_upstream() -> TestResult {
    let mut state = BuildState::new();
    state.load_game_data(game_data(Game::Poe2)?);
    state.new_build(Game::Poe2)?;
    assert!(matches!(
        state.import_party(SUPPORT),
        Err(BuildError::InvalidInput(text))
            if text == "Error parsing import code: 'PathOfBuilding2' root element missing"
    ));
    assert!(matches!(
        state.import_party("<PathOfBuilding2>"),
        Err(BuildError::InvalidInput(text)) if text.starts_with("Error loading import code: ")
    ));
    Ok(())
}

/// What upstream exports for a support whose only buff is the custom modifier "You and Nearby
/// Allies have +25 to Maximum Life" (`PartyTab:exportBuffs` with "Export Support" on).
const UPSTREAM_EXPORT: [(&str, &str); 3] = [
    ("PartyMemberStats", "MovementSpeedMod|percent|max=100"),
    ("Aura", "extraAura\n25|Custom:Default|Life|BASE|-|-|-\n---"),
    ("Curse", "--- Curse Limit ---\n1"),
];

#[test]
fn a_support_exports_the_text_of_upstream_and_a_party_member_imports_it() -> TestResult {
    let mut support = new_state()?;
    support.set_custom_modifier_blocks(vec![crate::CustomModifierInput {
        title: "Default".to_owned(),
        enabled: true,
        text: "You and Nearby Allies have +25 to Maximum Life".to_owned(),
    }])?;
    let saved = support.export_build_xml()?;
    assert!(!saved.contains("<ExportedBuffs"), "{saved}");
    support.set_party_export_support(true)?;
    let saved = support.export_build_xml()?;
    for (name, text) in UPSTREAM_EXPORT {
        let element = format!("<ExportedBuffs name=\"{name}\">{text}</ExportedBuffs>");
        assert!(saved.contains(&element), "{element} is not in {saved}");
    }
    let mut member = new_state()?;
    member.import_party(&saved)?;
    let buffed = life(&member)?;
    member.set_party_effects_enabled(false)?;
    assert!((buffed - life(&member)? - 25.0).abs() < 1e-9);
    Ok(())
}
