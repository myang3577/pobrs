//! Tests for desktop config input and custom modifier block commands.

use pob_app::CustomModifierInput;
use serde_json::json;

use crate::Workbench;
use crate::edit::ConfigValue;
use crate::tests::loaded_state;
use crate::views::BuildView;
use crate::views::config_views::{ConfigKind, CustomModBlockView};

type TestResult = Result<(), Box<dyn std::error::Error>>;

fn loaded_state_with_config(config_set: &str) -> Result<Workbench, Box<dyn std::error::Error>> {
    let state = loaded_state()?;
    state.import_build(&format!(
        r#"<PathOfBuilding><Build level="30" className="Marauder"/>
<Tree activeSpec="1"><Spec classId="1" ascendClassId="0" nodes="1"/></Tree>
<Config activeConfigSet="1"><ConfigSet id="1">{config_set}</ConfigSet></Config></PathOfBuilding>"#
    ))?;
    Ok(state)
}

#[test]
fn the_boss_tier_replaces_the_saved_placeholders_of_the_enemy() -> TestResult {
    let state = loaded_state_with_config(
        r#"<Placeholder name="enemyFireResist" number="50"/>
        <Placeholder name="ScorchStacks" number="1"/>"#,
    )?;
    let view = state.set_config_input(
        "enemyIsBoss".to_owned(),
        ConfigValue::Text {
            value: "None".to_owned(),
        },
    )?;
    let values = |name: &str| -> Vec<&str> {
        let placeholders = view.config_placeholders.iter();
        placeholders
            .filter(|entry| entry.name == name)
            .map(|entry| entry.value.as_str())
            .collect()
    };
    assert_eq!(values("enemyFireResist"), ["0"]);
    assert_eq!(values("ScorchStacks"), ["1"]);
    Ok(())
}

#[test]
fn set_config_input_updates_and_appends_inputs() -> TestResult {
    let state = loaded_state()?;
    let view = state.set_config_input(
        "usePowerCharges".to_owned(),
        ConfigValue::Bool { value: false },
    )?;
    let view = state
        .set_config_input("enemyLevel".to_owned(), ConfigValue::Number { value: 84.0 })
        .map(|new| (view, new))?;
    let config = |view: &BuildView| -> Vec<(String, ConfigKind, String)> {
        view.config
            .iter()
            .map(|c| (c.name.clone(), c.kind, c.value.clone()))
            .collect()
    };
    assert_eq!(
        config(&view.0)[1],
        (
            "usePowerCharges".to_owned(),
            ConfigKind::Bool,
            "false".to_owned()
        )
    );
    assert_eq!(
        config(&view.1)[2],
        ("enemyLevel".to_owned(), ConfigKind::Number, "84".to_owned())
    );
    assert!(
        state
            .set_config_input("x".to_owned(), ConfigValue::Number { value: f64::NAN })
            .is_err()
    );
    Ok(())
}

#[test]
fn config_payload_deserializes_from_ui_json() -> TestResult {
    let bool_value: ConfigValue = serde_json::from_value(json!({"type": "bool", "value": true}))?;
    let number: ConfigValue = serde_json::from_value(json!({"type": "number", "value": 2.5}))?;
    let text: ConfigValue = serde_json::from_value(json!({"type": "text", "value": "Uber"}))?;
    assert_eq!(bool_value, ConfigValue::Bool { value: true });
    assert_eq!(number, ConfigValue::Number { value: 2.5 });
    assert_eq!(
        text,
        ConfigValue::Text {
            value: "Uber".to_owned()
        }
    );
    Ok(())
}

#[test]
fn desktop_remove_config_input_clears_key_and_supports_undo() -> TestResult {
    let state = loaded_state()?;
    let noop = state.remove_config_input("missingKey")?;
    assert!(!noop.session.can_undo);

    let removed = state.remove_config_input("usePowerCharges")?;
    assert!(removed.session.can_undo);
    assert!(
        !removed
            .config
            .iter()
            .any(|input| input.name == "usePowerCharges")
    );

    let undone = state.undo_build()?;
    assert!(
        undone
            .config
            .iter()
            .any(|input| input.name == "usePowerCharges")
    );
    assert!(state.remove_config_input("  ").is_err());
    Ok(())
}

#[test]
fn custom_mod_input_and_block_edits_appear_in_build_view() -> TestResult {
    let custom_mod_state =
        loaded_state_with_config(r#"<Input name="customMods" string="+50 to maximum Life"/>"#)?;
    let custom_mod_view = custom_mod_state.build_view()?.ok_or("missing view")?;
    assert_eq!(
        custom_mod_view.custom_mod_blocks,
        vec![CustomModBlockView {
            title: "Default".to_owned(),
            enabled: true,
            text: "+50 to maximum Life".to_owned(),
        }]
    );
    assert!(
        !custom_mod_view
            .config
            .iter()
            .any(|input| input.name == "customMods")
    );

    let multi_state = loaded_state_with_config(
        r#"<Input name="customMods" string="legacy"/>
<CustomModifierBlock title="A" enabled="true">+10 to Strength</CustomModifierBlock>
<CustomModifierBlock title="Off" enabled="false">+99 to Intelligence</CustomModifierBlock>"#,
    )?;
    let multi_view = multi_state.build_view()?.ok_or("missing view")?;
    assert_eq!(multi_view.custom_mod_blocks.len(), 2);
    assert_eq!(multi_view.custom_mod_blocks[0].title, "A");
    assert!(multi_view.custom_mod_blocks[0].enabled);
    assert_eq!(multi_view.custom_mod_blocks[1].title, "Off");
    assert!(!multi_view.custom_mod_blocks[1].enabled);

    let make_block = |title: &str, enabled: bool, text: &str| CustomModifierInput {
        title: title.to_owned(),
        enabled,
        text: text.to_owned(),
    };
    let updated = multi_state.set_custom_modifier_blocks(vec![
        make_block("A", true, "+10 to Strength"),
        make_block("Off", false, "+99 to Intelligence"),
        make_block("Extra", true, "+100 to maximum Life"),
    ])?;
    assert_eq!(updated.custom_mod_blocks.len(), 3);
    let xml = multi_state.export_build()?.xml;
    assert!(xml.contains("title=\"Off\""));
    assert!(xml.contains("+99 to Intelligence"));
    assert!(xml.contains("+100 to maximum Life"));
    assert!(!xml.contains("name=\"customMods\""));

    assert!(
        multi_state
            .set_config_input(
                "customMods".to_owned(),
                ConfigValue::Text {
                    value: "+1 to Life".to_owned()
                }
            )
            .is_err()
    );
    Ok(())
}

#[test]
fn desktop_set_config_input_sets_text_inputs() -> TestResult {
    let state = loaded_state()?;
    let text = |value: &str| ConfigValue::Text {
        value: value.to_owned(),
    };
    let view = state.set_config_input("enemyIsBoss".to_owned(), text("Uber"))?;
    let value_of = |name: &str| {
        view.config
            .iter()
            .find(|input| input.name == name)
            .map(|input| (input.kind, input.value.clone()))
    };
    assert_eq!(
        value_of("enemyIsBoss"),
        Some((ConfigKind::Text, "Uber".to_owned()))
    );
    assert_eq!(view.level, 30);
    assert!(state.set_config_input(String::new(), text("x")).is_err());
    Ok(())
}

#[test]
fn text_config_value_deserializes() -> TestResult {
    let text: ConfigValue = serde_json::from_value(json!({"type": "text", "value": "Uber"}))?;
    assert_eq!(
        text,
        ConfigValue::Text {
            value: "Uber".to_owned()
        }
    );
    Ok(())
}
