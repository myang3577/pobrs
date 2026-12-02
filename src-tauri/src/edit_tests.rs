//! Tests for desktop header, item, skill group, gem, and preview commands.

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
