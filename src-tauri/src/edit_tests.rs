//! Tests for desktop header, item, skill group, gem, and preview commands.

use serde_json::json;

use pob_core::Game;

use pob_app::GemPick;

use crate::build_view::ConfigKind;
use crate::tests::{loaded_state, test_bundle_internal};
use crate::{ConfigValuePayload, DesktopState};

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

    let with_gem = state.add_gem(1, &GemPick::named("Vitality"), 20, 20)?;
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
fn desktop_character_choices_update_view_stats_and_history() -> TestResult {
    let state = loaded_state()?;
    let stat = |view: &crate::build_view::BuildView, name: &str| view.stats.get(name).copied();
    let base = state.set_character_choices(Some("None"), Some("None"), Some("None"))?;
    assert!(state.set_character_choices(None, None, None).is_err());

    let oak = state.set_character_choices(Some("Oak"), Some("Lunaris"), Some("Gruthkul"))?;
    assert_eq!(oak.bandit.as_deref(), Some("Oak"));
    assert_eq!(oak.pantheon_major.as_deref(), Some("Lunaris"));
    assert_eq!(oak.pantheon_minor.as_deref(), Some("Gruthkul"));
    assert!(stat(&oak, "Life") > stat(&base, "Life"));

    let kraityn = state.set_character_choices(Some("Kraityn"), None, None)?;
    assert!(stat(&kraityn, "MovementSpeedMod") > stat(&base, "MovementSpeedMod"));
    assert_eq!(kraityn.pantheon_major.as_deref(), Some("Lunaris"));
    assert_eq!(kraityn.pantheon_minor.as_deref(), Some("Gruthkul"));

    let alira = state.set_character_choices(Some("Alira"), Some("None"), None)?;
    assert!(stat(&alira, "FireResist") > stat(&base, "FireResist"));
    assert_eq!(alira.pantheon_major, None);
    assert_eq!(alira.pantheon_minor.as_deref(), Some("Gruthkul"));

    let undone = state.undo_build()?;
    assert_eq!(undone.bandit.as_deref(), Some("Kraityn"));
    assert_eq!(undone.pantheon_major.as_deref(), Some("Lunaris"));
    let redone = state.redo_build()?;
    assert_eq!(redone.bandit.as_deref(), Some("Alira"));
    assert_eq!(redone.pantheon_major, None);
    Ok(())
}

#[test]
fn desktop_character_choices_reject_unknown_values() -> TestResult {
    let state = loaded_state()?;
    let before = state.build_view()?.ok_or("missing build view")?;
    assert!(
        state
            .set_character_choices(Some("Bob"), None, None)
            .is_err()
    );
    assert!(
        state
            .set_character_choices(None, Some("Yugul"), None)
            .is_err()
    );
    let after = state.build_view()?.ok_or("missing build view")?;
    assert_eq!(after, before);
    assert!(!after.can_undo);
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
fn custom_mods_edit_overrides_imported_custom_modifier_block() -> TestResult {
    let state = loaded_state_with_config(
        r#"<CustomModifierBlock title="A" enabled="true">+10 to Strength</CustomModifierBlock>"#,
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

fn custom_mods_text(view: &crate::build_view::BuildView) -> Option<&str> {
    view.config
        .iter()
        .find(|input| input.name == "customMods")
        .map(|input| input.value.as_str())
}

#[test]
fn build_view_config_exposes_imported_custom_modifier_blocks_before_any_edit() -> TestResult {
    let state = loaded_state_with_config(
        r#"<Input name="customMods" string="legacy"/>
<CustomModifierBlock title="A" enabled="true">+10 to Strength</CustomModifierBlock>
<CustomModifierBlock title="B" enabled="true">+5 to Dexterity</CustomModifierBlock>
<CustomModifierBlock title="Off" enabled="false">+99 to Intelligence</CustomModifierBlock>"#,
    )?;
    let view = state.build_view()?.ok_or("missing view")?;
    let shown = "+10 to Strength\n+5 to Dexterity";
    assert_eq!(custom_mods_text(&view), Some(shown));
    let count = view
        .config
        .iter()
        .filter(|c| c.name == "customMods")
        .count();
    assert_eq!(count, 1, "the legacy input is replaced, not duplicated");

    // Applying the shown text back keeps it. The disabled block stays in the export.
    let text = ConfigValuePayload::Text {
        value: shown.to_owned(),
    };
    let edited = state.set_config_input("customMods".to_owned(), text)?;
    assert_eq!(custom_mods_text(&edited), Some(shown));
    let xml = state.export_build()?.xml;
    assert!(xml.contains("+10 to Strength") && xml.contains("+5 to Dexterity"));
    assert!(xml.contains("+99 to Intelligence"));
    Ok(())
}

#[test]
fn desktop_update_gem_edits_level_and_quality() -> TestResult {
    let patch = |level, quality| pob_app::GemUpdate {
        level,
        quality,
        ..pob_app::GemUpdate::default()
    };
    let state = loaded_state()?;
    let view = state.update_gem(0, 0, patch(Some(21), None))?;
    assert_eq!(view.skills[0].gems[0].level, Some(21));
    assert_eq!(view.skills[0].gems[0].quality, Some(5));

    let view = state.update_gem(0, 0, patch(None, Some(15)))?;
    assert_eq!(view.skills[0].gems[0].level, Some(21));
    assert_eq!(view.skills[0].gems[0].quality, Some(15));

    assert!(state.update_gem(0, 0, patch(None, None)).is_err());
    assert!(state.update_gem(0, 0, patch(Some(0), None)).is_err());
    assert!(state.update_gem(0, 5, patch(Some(20), None)).is_err());

    // Omitted gem.level in XML stays None when editing quality only.
    state.import_build(
        r#"<PathOfBuilding><Build level="30" className="Marauder"/>
<Tree activeSpec="1"><Spec classId="1" nodes="1"/></Tree>
<Skills activeSkillSet="1"><SkillSet id="1"><Skill enabled="true">
<Gem nameSpec="Cleave" enabled="true"/>
</Skill></SkillSet></Skills></PathOfBuilding>"#,
    )?;
    let view = state.update_gem(0, 0, patch(None, Some(20)))?;
    assert_eq!(view.skills[0].gems[0].level, None);
    assert_eq!(view.skills[0].gems[0].quality, Some(20));
    Ok(())
}

#[test]
fn desktop_update_item_text_preserves_variant_and_mod_ranges() -> TestResult {
    let state = loaded_state()?;
    state.import_build(
        r#"<PathOfBuilding><Build level="30" className="Marauder"/>
<Tree activeSpec="1"><Spec classId="1" nodes="1"/></Tree>
<Items activeItemSet="1">
<Item id="5" variant="2">Rarity: UNIQUE
Test Belt
Leather Belt
+40 to maximum Life<ModRange id="1" range="0.5"/></Item>
<ItemSet id="1"><Slot name="Belt" itemId="5" active="true"/></ItemSet>
</Items></PathOfBuilding>"#,
    )?;
    let view = state.update_item_text(
        "Belt",
        "Rarity: UNIQUE\nTest Belt\nLeather Belt\n+60 to maximum Life",
    )?;
    assert!(view.items[0].raw.contains("+60 to maximum Life"));
    let exported = state.export_build()?.xml;
    assert!(exported.contains("variant=\"2\""));
    assert!(exported.contains("<ModRange id=\"1\" range=\"0.5\"/>"));
    assert!(
        state
            .update_item_text("Ring 1", "Rarity: RARE\nRing")
            .is_err()
    );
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

#[test]
fn desktop_allocates_and_previews_node_paths() -> TestResult {
    let state = loaded_state()?;
    state.toggle_passive_node(2)?;
    let preview = state.preview_nodes_allocation(&[2, 3])?;
    assert!(preview.allocated);
    assert_eq!(preview.node_id, 3);
    assert!(preview.deltas.iter().any(|delta| delta.stat == "Str"));
    assert_eq!(
        state.build_view()?.ok_or("missing view")?.allocated_nodes,
        vec![1]
    );

    let view = state.allocate_passive_nodes(&[2, 3])?;
    assert_eq!(view.allocated_nodes, vec![1, 2, 3]);
    assert!(state.allocate_passive_nodes(&[2, 99]).is_err());
    assert!(state.preview_nodes_allocation(&[]).is_err());
    let after = state.build_view()?.ok_or("missing view")?;
    assert_eq!(after.allocated_nodes, vec![1, 2, 3]);
    Ok(())
}

#[test]
fn desktop_new_build_starts_clean_build_for_each_game() -> TestResult {
    let state = loaded_state()?;
    let poe1 = state.new_build(Game::Poe1)?;
    assert_eq!(poe1.class_name.as_deref(), Some("Marauder"));
    assert_eq!(poe1.level, 1);
    assert_eq!(poe1.allocated_nodes, vec![1], "only the class start node");
    assert!(poe1.skills.is_empty() && poe1.items.is_empty());
    assert!(poe1.evaluated);

    let poe2 = state.new_build(Game::Poe2)?;
    assert_eq!(poe2.class_name.as_deref(), Some("Warrior"));
    assert!(!poe2.evaluated);
    assert_eq!(state.status()?.status.active_game, Game::Poe2);
    let exported = state.export_build()?;
    assert!(exported.xml.starts_with("<PathOfBuilding2"));
    Ok(())
}

#[test]
fn desktop_mastery_effect_and_cluster_counts_update_view_and_undo() -> TestResult {
    let state = loaded_state()?;
    let mut bundle = test_bundle_internal(Game::Poe1)?;
    let mut raw_tree = serde_json::to_value(&bundle.tree)?;
    raw_tree["mastery_effects"] = json!({
        "101": ["+50 to maximum Life"],
        "102": ["+30 to Strength"]
    });
    raw_tree["nodes"]
        .as_array_mut()
        .ok_or("missing nodes")?
        .push(json!({
            "id": 4, "name": "Life Mastery", "kind": "mastery", "ascendancy_name": null,
            "class_start_index": null, "group_id": 7, "orbit": 1, "orbit_index": 1,
            "out_edges": [], "in_edges": [2], "stats": [], "grant_passive_points": 0,
            "mastery_effect_ids": [101, 102]
        }));
    let mastery_tree: pob_data_gen::tree::PassiveTreeData = serde_json::from_value(raw_tree)?;
    bundle.trees.insert("test".to_owned(), mastery_tree.clone());
    bundle.tree = mastery_tree;
    state.lock()?.load_bundle(bundle);

    let graph = state
        .tree_viewport_data(Game::Poe1)?
        .ok_or("missing graph")?;
    let mastery_node = graph
        .nodes
        .iter()
        .find(|n| n.id == 4)
        .ok_or("missing mastery node")?;
    assert_eq!(mastery_node.mastery_effects.len(), 2);
    assert_eq!(mastery_node.mastery_effects[0].id, 101);

    state.import_build(
        "<PathOfBuilding><Build level=\"30\" className=\"Marauder\"/>\
        <Tree activeSpec=\"1\"><Spec classId=\"1\" nodes=\"1,2,4,65536\"/></Tree></PathOfBuilding>",
    )?;
    let cluster_view = state.build_view()?.ok_or("missing cluster view")?;
    assert_eq!(cluster_view.allocation_counts.points, 3);
    assert_eq!(cluster_view.allocation_counts.total, 4);
    let cluster_life = cluster_view
        .stats
        .get("Life")
        .copied()
        .ok_or("missing cluster Life")?;

    let with_effect = state.set_mastery_effect(4, Some(101))?;
    assert_eq!(with_effect.mastery_effects.get(&4), Some(&101));
    let life_after = with_effect
        .stats
        .get("Life")
        .copied()
        .ok_or("missing Life")?;
    assert!((life_after - cluster_life - 50.0).abs() < 1e-6);

    let undone = state.undo_build()?;
    assert!(undone.mastery_effects.is_empty());
    let redone = state.redo_build()?;
    assert_eq!(redone.mastery_effects.get(&4), Some(&101));
    Ok(())
}

#[test]
fn desktop_toggle_flask_recalculates_stats_and_undoes() -> TestResult {
    let state = loaded_state()?;
    let base_fire = state
        .build_view()?
        .ok_or("missing view")?
        .stats
        .get("FireResist")
        .copied()
        .ok_or("missing FireResist")?;

    let equipped = state.equip_custom_item(
        "Flask 1",
        "Rarity: MAGIC\nAmple Granite Flask of the Salamander\nGranite Flask\n+25% to Fire Resistance",
    )?;
    let flask = equipped
        .items
        .iter()
        .find(|item| item.slot == "Flask 1")
        .ok_or("missing Flask 1")?;
    assert!(flask.active);
    let active_fire = equipped
        .stats
        .get("FireResist")
        .copied()
        .ok_or("missing FireResist")?;
    assert!((active_fire - base_fire - 25.0).abs() < 1e-6);

    let toggled_off = state.toggle_flask("Flask 1")?;
    assert!(
        !toggled_off
            .items
            .iter()
            .find(|item| item.slot == "Flask 1")
            .ok_or("missing Flask 1")?
            .active
    );
    let off_fire = toggled_off
        .stats
        .get("FireResist")
        .copied()
        .ok_or("missing FireResist")?;
    assert!((off_fire - base_fire).abs() < 1e-6);

    let undone = state.undo_build()?;
    assert!(
        undone
            .items
            .iter()
            .find(|item| item.slot == "Flask 1")
            .ok_or("missing Flask 1")?
            .active
    );
    let redone = state.redo_build()?;
    assert!(
        !redone
            .items
            .iter()
            .find(|item| item.slot == "Flask 1")
            .ok_or("missing Flask 1")?
            .active
    );

    assert!(state.toggle_flask("Ring 1").is_err());
    assert!(state.toggle_flask("Flask 2").is_err());
    Ok(())
}

#[test]
fn desktop_remove_gem_updates_view_and_undoes() -> TestResult {
    let state = loaded_state()?;
    let with_two = state.add_gem(0, &GemPick::named("Melee Physical Damage"), 20, 20)?;
    assert_eq!(with_two.skills[0].gems.len(), 2);

    let removed = state.remove_gem(0, 0)?;
    assert_eq!(removed.skills[0].gems.len(), 1);
    assert_eq!(removed.skills[0].gems[0].name_spec, "Melee Physical Damage");

    let undone = state.undo_build()?;
    assert_eq!(undone.skills[0].gems.len(), 2);
    assert_eq!(undone.skills[0].gems[0].name_spec, "Cleave");

    assert!(state.remove_gem(0, 9).is_err());
    assert!(state.remove_gem(9, 0).is_err());
    Ok(())
}
