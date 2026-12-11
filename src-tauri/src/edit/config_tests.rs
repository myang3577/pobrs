//! Tests for desktop config input and custom modifier block commands.

use pob_app::CustomModifierInput;
use serde_json::json;

use crate::DesktopState;
use crate::build_view::{BuildView, ConfigKind, CustomModBlockView};
use crate::edit::ConfigValuePayload;
use crate::tests::loaded_state;

type TestResult = Result<(), Box<dyn std::error::Error>>;

fn loaded_state_with_config(config_set: &str) -> Result<DesktopState, Box<dyn std::error::Error>> {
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
        ConfigValuePayload::Text {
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
        ConfigValuePayload::Bool { value: false },
    )?;
    let view = state
        .set_config_input(
            "enemyLevel".to_owned(),
            ConfigValuePayload::Number { value: 84.0 },
        )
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
            .set_config_input(
                "x".to_owned(),
                ConfigValuePayload::Number { value: f64::NAN }
            )
            .is_err()
    );
    Ok(())
}

#[test]
fn config_payload_deserializes_from_ui_json() -> TestResult {
    let bool_value: ConfigValuePayload =
        serde_json::from_value(json!({"type": "bool", "value": true}))?;
    let number: ConfigValuePayload =
        serde_json::from_value(json!({"type": "number", "value": 2.5}))?;
    let text: ConfigValuePayload =
        serde_json::from_value(json!({"type": "text", "value": "Uber"}))?;
    assert_eq!(bool_value, ConfigValuePayload::Bool { value: true });
    assert_eq!(number, ConfigValuePayload::Number { value: 2.5 });
    assert_eq!(
        text,
        ConfigValuePayload::Text {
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
fn build_view_converts_legacy_custom_mods_and_preserves_multi_block_edits() -> TestResult {
    let legacy_state =
        loaded_state_with_config(r#"<Input name="customMods" string="+50 to maximum Life"/>"#)?;
    let legacy_view = legacy_state.build_view()?.ok_or("missing view")?;
    assert_eq!(
        legacy_view.custom_mod_blocks,
        vec![CustomModBlockView {
            title: "Default".to_owned(),
            enabled: true,
            text: "+50 to maximum Life".to_owned(),
        }]
    );
    assert!(
        !legacy_view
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
                ConfigValuePayload::Text {
                    value: "+1 to Life".to_owned()
                }
            )
            .is_err()
    );
    Ok(())
}
