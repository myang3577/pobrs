use pob_app::{NodePowerRequest, PowerMetric};
use pob_workbench::edit::{ConfigValue, party::PartyEdit};
use serde_json::json;

#[test]
fn config_values_deserialize_with_type_tags() -> Result<(), serde_json::Error> {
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
fn party_edits_deserialize_with_type_tags() -> Result<(), serde_json::Error> {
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
fn node_power_requests_deserialize_with_a_tagged_metric() -> Result<(), serde_json::Error> {
    let request = serde_json::from_value::<NodePowerRequest>(json!({
        "metric": {"kind": "stat", "stat": "Life"},
        "max_depth": null,
        "weapon_set": 0
    }))?;
    assert_eq!(
        request,
        NodePowerRequest {
            metric: PowerMetric::Stat("Life".to_owned()),
            max_depth: None,
            weapon_set: 0,
        }
    );
    Ok(())
}
