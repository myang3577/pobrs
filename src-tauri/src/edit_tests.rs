//! Tests for desktop header, item, skill group, gem, and preview commands.

use serde_json::json;

use crate::ConfigValuePayload;
use crate::build_view::ConfigKind;
use crate::tests::loaded_state;

type TestResult = Result<(), Box<dyn std::error::Error>>;

#[test]
fn desktop_header_and_main_skill_edits_return_updated_view() -> TestResult {
    let state = loaded_state()?;
    let view = state.set_build_header(
        85,
        "Marauder",
        Some("Berserker".to_owned()),
        Some("Oak".to_owned()),
    )?;
    assert_eq!(view.level, 85);
    assert_eq!(view.ascend_class_name.as_deref(), Some("Berserker"));
    assert_eq!(view.bandit.as_deref(), Some("Oak"));
    assert_eq!(view.main_socket_group, 1);

    let with_group =
        state.add_skill_group(Some("Secondary".to_owned()), Some("Helmet".to_owned()))?;
    assert_eq!(with_group.skills.len(), 2);
    assert!(!with_group.skills[1].include_in_full_dps);

    let full_dps = state.set_skill_group_full_dps(1, true)?;
    assert!(full_dps.skills[1].include_in_full_dps);

    let with_gem = state.add_gem(1, "Vitality", 20, 20)?;
    assert_eq!(with_gem.skills[1].gems[0].name_spec, "Vitality");

    let switched_main = state.set_main_socket_group(2)?;
    assert_eq!(switched_main.main_socket_group, 2);

    let removed = state.remove_skill_group(0)?;
    assert_eq!(removed.skills.len(), 1);
    assert_eq!(removed.main_socket_group, 1);
    Ok(())
}

#[test]
fn desktop_item_and_node_preview_commands_work() -> TestResult {
    let state = loaded_state()?;
    let preview = state.preview_node_toggle(3)?;
    assert!(preview.allocated);
    assert_eq!(
        state.build_view()?.ok_or("missing view")?.allocated_nodes,
        vec![1, 2]
    );

    let equipped = state.equip_custom_item(
        "Belt",
        "Rarity: RARE\nTest Belt\nLeather Belt\n+40 to maximum Life",
    )?;
    assert!(equipped.items.iter().any(|item| item.slot == "Belt"));

    let unequipped = state.unequip_slot("Belt")?;
    assert!(!unequipped.items.iter().any(|item| item.slot == "Belt"));
    Ok(())
}

#[test]
fn desktop_set_build_header_rejects_unknown_class_without_bricking_build() -> TestResult {
    let state = loaded_state()?;
    let err = state.set_build_header(90, "NotAClass", None, None);
    assert!(err.is_err());

    let view = state.build_view()?.ok_or("missing build view")?;
    assert_eq!(view.class_name.as_deref(), Some("Marauder"));
    assert!(view.evaluated);
    Ok(())
}

#[test]
fn desktop_item_title_strips_item_class_and_separators() -> TestResult {
    let state = loaded_state()?;
    let rare = state.equip_custom_item(
        "Ring 2",
        "Item Class: Rings\nRarity: Rare\nDoom Bite\nSteel Ring\n--------\n+20 to Strength",
    )?;
    let ring = rare
        .items
        .iter()
        .find(|item| item.slot == "Ring 2")
        .ok_or("missing Ring 2")?;
    assert_eq!(ring.title, "Doom Bite — Steel Ring");

    let normal = state.equip_custom_item(
        "Belt",
        "Item Class: Belts\nRarity: Normal\nLeather Belt\n--------\nItem Level: 80",
    )?;
    let belt = normal
        .items
        .iter()
        .find(|item| item.slot == "Belt")
        .ok_or("missing Belt")?;
    assert_eq!(belt.title, "Leather Belt");
    Ok(())
}

#[test]
fn desktop_set_config_input_sets_text_inputs() -> TestResult {
    let state = loaded_state()?;
    let text = |value: &str| ConfigValuePayload::Text {
        value: value.to_owned(),
    };
    state.set_config_input("enemyIsBoss".to_owned(), text("Uber"))?;
    let mods = "+100 to maximum Life\n50% increased Fire Damage";
    let view = state.set_config_input("customMods".to_owned(), text(mods))?;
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
    assert_eq!(
        value_of("customMods"),
        Some((ConfigKind::Text, mods.to_owned()))
    );
    assert_eq!(view.level, 30);
    assert!(state.set_config_input(String::new(), text("x")).is_err());
    Ok(())
}

#[test]
fn custom_mods_edit_overrides_imported_custom_modifier_block() -> TestResult {
    let state = loaded_state()?;
    state.import_build(
        r#"<PathOfBuilding><Build level="30" className="Marauder"/>
<Tree activeSpec="1"><Spec classId="1" ascendClassId="0" nodes="1"/></Tree>
<Config activeConfigSet="1"><ConfigSet id="1">
<CustomModifierBlock title="A" enabled="true">+10 to Strength</CustomModifierBlock>
</ConfigSet></Config></PathOfBuilding>"#,
    )?;
    let exported = state.export_build()?;
    assert!(exported.xml.contains("+10 to Strength"));
    let mods = "+100 to maximum Life";
    let view = state.set_config_input(
        "customMods".to_owned(),
        ConfigValuePayload::Text {
            value: mods.to_owned(),
        },
    )?;
    let shown = view.config.iter().find(|input| input.name == "customMods");
    assert_eq!(shown.map(|input| input.value.as_str()), Some(mods));
    let xml = state.export_build()?.xml;
    assert!(xml.contains("+100 to maximum Life"));
    assert!(!xml.contains("+10 to Strength"));
    Ok(())
}

#[test]
fn text_config_payload_deserializes_from_ui_json() -> TestResult {
    let text: ConfigValuePayload =
        serde_json::from_value(json!({"type": "text", "value": "Uber"}))?;
    assert_eq!(
        text,
        ConfigValuePayload::Text {
            value: "Uber".to_owned()
        }
    );
    Ok(())
}
