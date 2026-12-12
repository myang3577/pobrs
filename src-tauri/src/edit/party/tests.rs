//! Tests for the desktop command of the Party tab.

use serde_json::json;

use crate::edit::party::PartyEdit;
use crate::tests::loaded_state;

type TestResult = Result<(), Box<dyn std::error::Error>>;

const SUPPORT: &str = r#"<PathOfBuilding><Party><ExportedBuffs name="Aura">Vitality
150
50|Skill:Vitality|Life|INC|-|-|type=GlobalEffect/effectType=Aura
---</ExportedBuffs></Party></PathOfBuilding>"#;

#[test]
fn an_import_fills_the_boxes_and_raises_the_stats() -> TestResult {
    let state = loaded_state()?;
    let input = SUPPORT.to_owned();
    let view = state.edit_party(PartyEdit::Import { input })?;
    let aura = view
        .party
        .boxes
        .iter()
        .find(|b| b.name == "Aura")
        .ok_or("no Aura box")?;
    assert!(aura.text.starts_with("Vitality\n150"));
    assert_eq!(aura.summary, ["Vitality: 150%"]);
    let life = |view: &crate::BuildView| view.stats.get("Life").copied();
    let buffed = life(&view).ok_or("no Life")?;
    let view = state.edit_party(PartyEdit::Effects { enabled: false })?;
    assert!(!view.party.effects_enabled);
    assert!(life(&view).ok_or("no Life")? < buffed);
    Ok(())
}

#[test]
fn party_edits_deserialize_from_ui_json() -> TestResult {
    let edit: PartyEdit =
        serde_json::from_value(json!({"type": "showAdvancedTools", "value": true}))?;
    assert_eq!(edit, PartyEdit::ShowAdvancedTools { value: true });
    let edit: PartyEdit = serde_json::from_value(json!({"type": "exportSupport", "value": true}))?;
    assert_eq!(edit, PartyEdit::ExportSupport { value: true });
    let edit: PartyEdit = serde_json::from_value(json!({"type": "clear"}))?;
    assert_eq!(edit, PartyEdit::Clear);
    let edit: PartyEdit =
        serde_json::from_value(json!({"type": "text", "name": "Warcry Skills", "text": "x"}))?;
    assert_eq!(
        edit,
        PartyEdit::Text {
            name: "Warcry Skills".to_owned(),
            text: "x".to_owned()
        }
    );
    Ok(())
}

#[test]
fn unknown_boxes_and_destinations_are_errors() -> TestResult {
    let state = loaded_state()?;
    let text = PartyEdit::Text {
        name: "Nope".to_owned(),
        text: String::new(),
    };
    assert!(state.edit_party(text).is_err());
    let destination = PartyEdit::Destination {
        destination: "Nope".to_owned(),
    };
    assert!(state.edit_party(destination).is_err());
    let view = state.edit_party(PartyEdit::Destination {
        destination: "Curse".to_owned(),
    })?;
    assert_eq!(view.party.destination, "Curse");
    Ok(())
}

#[test]
fn export_support_is_saved_and_an_undo_restores_it() -> TestResult {
    let state = loaded_state()?;
    let view = state.edit_party(PartyEdit::ExportSupport { value: true })?;
    assert!(view.export_party);
    let saved = state.export_build()?.xml;
    assert!(saved.contains(r#"exportParty="true""#), "{saved}");
    let view = state.undo_build()?;
    assert!(!view.export_party);
    Ok(())
}
