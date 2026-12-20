//! Unit tests for config inputs, previews, and multi-block custom modifiers.

use pob_core::Game;
use pob_core::build_xml::{BuildDocument, ConfigInput};
use pob_data_gen::game_data::ConfigOptionValue;

use crate::tests::edit::{doc, state_with};
use crate::{BuildError, BuildState, CustomModifierInput, evaluate_build};

type TestResult = Result<(), Box<dyn std::error::Error>>;

const CONFIG_XML: &str = r#"<PathOfBuilding>
<Build level="72" className="Marauder"/>
<Tree activeSpec="1"><Spec classId="1" nodes="1"/></Tree>
<Config activeConfigSet="1"><ConfigSet id="1">
  <Input name="enemyIsBoss" string="Pinnacle"/>
  <Input name="enemyLevel" number="90"/>
  <Input name="usePowerCharges" boolean="true"/>
</ConfigSet></Config>
</PathOfBuilding>"#;

pub(super) fn mod_block(title: &str, enabled: bool, text: &str) -> CustomModifierInput {
    CustomModifierInput {
        title: title.to_owned(),
        enabled,
        text: text.to_owned(),
    }
}

#[test]
fn remove_config_input_deletes_key_and_supports_undo_and_absent_noop() -> TestResult {
    let mut state = state_with(CONFIG_XML)?;

    state.remove_config_input("nonexistent")?;
    assert!(!state.can_undo(), "absent key must record no history entry");

    state.remove_config_input("usePowerCharges")?;
    assert!(state.can_undo());
    assert!(
        !doc(&state)?.config_sets[0]
            .inputs
            .iter()
            .any(|input| input.name() == "usePowerCharges")
    );

    state.undo()?;
    assert!(
        doc(&state)?.config_sets[0]
            .inputs
            .iter()
            .any(|input| input.name() == "usePowerCharges")
    );

    assert!(matches!(
        state.remove_config_input("   "),
        Err(BuildError::InvalidInput(_))
    ));
    assert!(matches!(
        BuildState::new().remove_config_input("enemyLevel"),
        Err(BuildError::NoActiveBuild)
    ));
    Ok(())
}

#[test]
fn remove_config_input_on_empty_config_sets_is_noop() -> TestResult {
    let mut state =
        state_with(r#"<PathOfBuilding><Build level="50" className="Marauder"/></PathOfBuilding>"#)?;
    state.remove_config_input("enemyLevel")?;
    assert_eq!(
        doc(&state)?.config_sets,
        [] as [pob_core::build_xml::ConfigSet; 0]
    );
    assert!(!state.can_undo());
    Ok(())
}

fn data_with_monster_tables(game: Game) -> Result<crate::GameData, Box<dyn std::error::Error>> {
    let mut game_data = crate::tests::game_data(game)?;
    let accuracy: Vec<f64> = (1..=100).map(|lvl| f64::from(lvl) * 50.0).collect();
    let damage: Vec<f64> = (1..=100).map(|lvl| f64::from(lvl) * 20.0).collect();
    let tables = serde_json::json!({
        "monster_tables": { "monsterAccuracyTable": accuracy, "monsterDamageTable": damage }
    });
    game_data.constants = pob_fixtures::constants_with(game, tables)?;
    Ok(game_data)
}

fn enemy_level_build_xml(root: &str, class: &str, level: u32, enemy_level: Option<u32>) -> String {
    let override_tag = enemy_level.map_or_else(String::new, |lvl| {
        format!(r#"<Input name="enemyLevel" number="{lvl}"/>"#)
    });
    format!(
        r#"<{root}>
<Build level="{level}" className="{class}"/>
<Tree activeSpec="1"><Spec classId="1" nodes="1"/></Tree>
<Config activeConfigSet="1"><ConfigSet id="1">
  <Input name="enemyIsBoss" string="None"/>
  {override_tag}
  <CustomModifierBlock title="Def" enabled="true">+5000 to Armour</CustomModifierBlock>
</ConfigSet></Config>
</{root}>"#
    )
}

fn assert_enemy_level_removal_restores_default(
    game: Game,
    root: &str,
    class: &str,
    level: u32,
) -> TestResult {
    let game_data = data_with_monster_tables(game)?;
    let default_xml = enemy_level_build_xml(root, class, level, None);
    let override_xml = enemy_level_build_xml(root, class, level, Some(95));
    let mut state = state_with(&override_xml)?;
    let default_out = evaluate_build(&BuildDocument::parse(&default_xml)?, &game_data)?;
    let custom_out = evaluate_build(doc(&state)?, &game_data)?;
    assert_ne!(
        custom_out.stats.get("PhysicalDamageReduction"),
        default_out.stats.get("PhysicalDamageReduction"),
        "enemyLevel 95 must change physical damage reduction for {game:?}"
    );

    state.remove_config_input("enemyLevel")?;
    let restored = evaluate_build(doc(&state)?, &game_data)?;
    assert_eq!(
        restored.stats.get("PhysicalDamageReduction"),
        default_out.stats.get("PhysicalDamageReduction")
    );
    Ok(())
}

#[test]
fn removing_enemy_level_restores_default_enemy_level_in_poe1_and_poe2() -> TestResult {
    assert_enemy_level_removal_restores_default(Game::Poe1, "PathOfBuilding", "Marauder", 60)?;
    assert_enemy_level_removal_restores_default(Game::Poe2, "PathOfBuilding2", "Warrior", 65)?;
    Ok(())
}

#[test]
fn set_custom_modifier_blocks_preserves_blocks_removes_legacy_and_skips_noop() -> TestResult {
    let xml = r#"<PathOfBuilding>
<Build level="10" className="Marauder"/>
<Config activeConfigSet="1"><ConfigSet id="1">
  <Input name="customMods" string="legacy mod"/>
  <CustomModifierBlock title="A" enabled="true">+10 to Strength</CustomModifierBlock>
  <CustomModifierBlock title="Off" enabled="false">+99 to Intelligence</CustomModifierBlock>
</ConfigSet></Config>
</PathOfBuilding>"#;
    let mut state = state_with(xml)?;

    let blocks = vec![
        mod_block("A", true, "+10 to Strength"),
        mod_block("Off", false, "+99 to Intelligence"),
        mod_block("Buffs", true, "+25 to maximum Life"),
    ];
    state.set_custom_modifier_blocks(blocks.clone())?;
    let set = &doc(&state)?.config_sets[0];
    assert_eq!(
        set.custom_modifier_blocks
            .iter()
            .map(|block| (block.title.as_str(), block.enabled, block.text.as_str()))
            .collect::<Vec<_>>(),
        [
            ("A", true, "+10 to Strength"),
            ("Off", false, "+99 to Intelligence"),
            ("Buffs", true, "+25 to maximum Life"),
        ]
    );
    assert!(
        !set.inputs.iter().any(|input| input.name() == "customMods"),
        "legacy customMods input must be removed"
    );
    assert_eq!(
        set.effective_custom_mods().as_deref(),
        Some("+10 to Strength\n+25 to maximum Life")
    );

    // Setting the exact same list again records no additional undo entry.
    let before_xml = state.export_build_xml()?;
    state.undo()?;
    state.redo()?;
    assert_eq!(state.export_build_xml()?, before_xml);
    let mut fresh = state_with(&before_xml)?;
    fresh.set_custom_modifier_blocks(blocks)?;
    assert!(
        !fresh.can_undo(),
        "unchanged blocks must record no undo entry"
    );

    let reparsed = BuildDocument::parse(&before_xml)?;
    assert_eq!(reparsed.config_sets[0].custom_modifier_blocks.len(), 3);
    assert_eq!(reparsed.config_sets[0].inputs, [] as [ConfigInput; 0]);
    Ok(())
}

#[test]
fn set_config_text_rejects_custom_mods() -> TestResult {
    let mut state = state_with(CONFIG_XML)?;
    assert!(matches!(
        state.set_config_text("customMods", "+10 to Strength"),
        Err(BuildError::InvalidInput(_))
    ));
    assert!(!state.can_undo());
    Ok(())
}

fn text_input<'a>(state: &'a BuildState, name: &str) -> Result<Option<&'a str>, BuildError> {
    Ok(doc(state)?.config_sets[0]
        .inputs
        .iter()
        .find_map(|input| match input {
            ConfigInput::Text { name: key, value } if key == name => Some(value.as_str()),
            _ => None,
        }))
}

#[test]
fn a_boss_skill_preset_sets_the_enemy_damage_type_and_none_resets_it() -> TestResult {
    let mut state = state_with(CONFIG_XML)?;
    state.load_game_data(crate::tests::game_data(Game::Poe1)?);
    state.set_config_text("enemyDamageType", "Physical")?;
    state.set_config_text("presetBossSkills", "None")?;
    assert_eq!(text_input(&state, "enemyDamageType")?, Some("Physical"));

    state.set_config_text("presetBossSkills", "Atziri Flameblast")?;
    assert_eq!(text_input(&state, "enemyDamageType")?, Some("Spell"));
    state.set_config_text("presetBossSkills", "None")?;
    assert_eq!(text_input(&state, "enemyDamageType")?, Some("Average"));

    state.set_config_text("presetBossSkills", "Atziri Flameblast")?;
    state.remove_config_input("presetBossSkills")?;
    assert_eq!(text_input(&state, "presetBossSkills")?, None);
    assert_eq!(text_input(&state, "enemyDamageType")?, Some("Average"));
    Ok(())
}

#[test]
fn a_config_preview_leaves_the_build_unchanged() -> TestResult {
    let mut state = state_with(CONFIG_XML)?;
    state.load_game_data(crate::tests::game_data(Game::Poe1)?);
    let before = doc(&state)?.clone();
    state.preview_config_value("usePowerCharges", ConfigOptionValue::Bool(false))?;
    state.preview_config_value(
        "resourceGainMode",
        ConfigOptionValue::Text("MAX".to_owned()),
    )?;
    assert_eq!(doc(&state)?, &before);
    assert!(!state.can_undo());
    assert!(matches!(
        state.preview_config_value("unknownOption", ConfigOptionValue::Bool(true)),
        Err(BuildError::InvalidInput(_))
    ));
    Ok(())
}

#[test]
fn a_config_preview_takes_a_checkbox_value_or_a_list_entry() -> TestResult {
    let mut state = state_with(CONFIG_XML)?;
    state.load_game_data(crate::tests::game_data(Game::Poe1)?);
    for (id, value) in [
        ("usePowerCharges", ConfigOptionValue::Text("MAX".to_owned())),
        ("conditionStationary", ConfigOptionValue::Number(1.0)),
    ] {
        assert!(matches!(
            state.preview_config_value(id, value),
            Err(BuildError::InvalidInput(_))
        ));
    }
    Ok(())
}
