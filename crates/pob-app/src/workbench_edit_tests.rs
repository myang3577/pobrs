//! Tests for header, item, skill group, gem edits, and node hover diff preview.

use pob_core::Game;
use pob_core::build_xml::ConfigInput;

use super::*;
use crate::edit_tests::{doc, state_with};

type TestResult = Result<(), Box<dyn std::error::Error>>;

const POE1_BUILD: &str = r#"<PathOfBuilding>
  <Build level="30" className="Marauder" ascendClassName="Juggernaut" mainSocketGroup="1" bandit="Alira"/>
  <Tree activeSpec="1"><Spec classId="1" nodes="1"/></Tree>
  <Skills activeSkillSet="1">
    <SkillSet id="1">
      <Skill enabled="true" slot="Weapon 1" label="Main">
        <Gem nameSpec="Cleave" level="20" quality="5" enabled="true" count="1"/>
      </Skill>
    </SkillSet>
  </Skills>
  <Items activeItemSet="1">
    <Item id="1">Rarity: RARE
Doom Bite
Steel Ring
+10 to Strength</Item>
    <ItemSet id="1">
      <Slot name="Ring 1" itemId="1" active="true"/>
    </ItemSet>
  </Items>
  <Config activeConfigSet="1">
    <ConfigSet id="1">
      <Input name="bandit" string="Alira"/>
    </ConfigSet>
  </Config>
</PathOfBuilding>"#;

const POE2_BUILD: &str = r#"<PathOfBuilding2>
  <Build level="10" className="Sorceress" mainSocketGroup="1"/>
  <Tree activeSpec="1"><Spec classId="1" nodes="1"/></Tree>
</PathOfBuilding2>"#;

#[test]
fn sets_build_header_and_clamps_level_and_syncs_summary() -> TestResult {
    let mut state = state_with(POE1_BUILD)?;
    state.load_bundle(tests::bundle(Game::Poe1)?);
    state.set_build_header(
        150,
        "Witch",
        Some("Necromancer".to_owned()),
        Some("Oak".to_owned()),
    )?;

    let build = doc(&state)?;
    assert_eq!(build.meta.level, 100);
    assert_eq!(build.meta.class_name.as_deref(), Some("Witch"));
    assert_eq!(build.meta.ascend_class_name.as_deref(), Some("Necromancer"));
    assert_eq!(build.meta.bandit.as_deref(), Some("Oak"));
    assert_eq!(
        build.config_sets[0].inputs[0],
        ConfigInput::Text {
            name: "bandit".to_owned(),
            value: "Oak".to_owned()
        }
    );
    let summary = state.status().active_build.ok_or("missing summary")?;
    assert_eq!(summary.level, 100);
    assert_eq!(summary.class_name.as_deref(), Some("Witch"));

    state.set_build_header(0, "Marauder", None, Some("None".to_owned()))?;
    assert_eq!(doc(&state)?.meta.level, 1);
    assert_eq!(doc(&state)?.meta.ascend_class_name, None);
    assert_eq!(doc(&state)?.meta.bandit, None);
    assert_eq!(doc(&state)?.specs[0].class_id, Some(1));
    Ok(())
}

#[test]
fn rejects_invalid_header_inputs_and_ignores_bandit_for_poe2() -> TestResult {
    let mut poe1 = state_with(POE1_BUILD)?;
    assert!(matches!(
        poe1.set_build_header(50, " ", None, None),
        Err(AppError::InvalidInput(_))
    ));
    assert!(matches!(
        poe1.set_build_header(50, "Marauder", None, Some("Bob".to_owned())),
        Err(AppError::InvalidInput(_))
    ));

    let mut poe2 = state_with(POE2_BUILD)?;
    poe2.set_build_header(
        45,
        "Monk",
        Some("Invoker".to_owned()),
        Some("Alira".to_owned()),
    )?;
    assert_eq!(doc(&poe2)?.meta.bandit, None);
    Ok(())
}

#[test]
fn equips_and_unequips_items_and_recalculates() -> TestResult {
    let mut state = state_with(POE1_BUILD)?;
    state.load_bundle(tests::bundle(Game::Poe1)?);
    let before = evaluate_build(doc(&state)?, state.bundle(Game::Poe1).ok_or("no bundle")?)?;

    state.equip_custom_item(
        "Ring 2",
        "Rarity: RARE\nBlood Band\nRuby Ring\n+30 to Strength",
    )?;
    assert_eq!(doc(&state)?.items.len(), 2);
    assert_eq!(doc(&state)?.item_sets[0].slots.len(), 2);

    let after = evaluate_build(doc(&state)?, state.bundle(Game::Poe1).ok_or("no bundle")?)?;
    assert!(after.stat("Str") > before.stat("Str"));

    state.unequip_slot("Ring 2")?;
    let cleared = evaluate_build(doc(&state)?, state.bundle(Game::Poe1).ok_or("no bundle")?)?;
    assert_eq!(cleared.stat("Str"), before.stat("Str"));
    assert!(matches!(
        state.unequip_slot("Belt"),
        Err(AppError::NotFound(_))
    ));
    Ok(())
}

#[test]
fn manages_skill_groups_gems_full_dps_and_main_socket_group() -> TestResult {
    let mut state = state_with(POE1_BUILD)?;
    state.add_skill_group(Some("Aura".to_owned()), Some("Helmet".to_owned()))?;
    assert_eq!(doc(&state)?.skill_sets[0].groups.len(), 2);

    state.add_gem(1, "Determination", 21, 20)?;
    let aura = &doc(&state)?.skill_sets[0].groups[1];
    assert_eq!(aura.gems.len(), 1);
    assert_eq!(aura.gems[0].name_spec, "Determination");
    assert_eq!(aura.gems[0].level, Some(21));
    assert_eq!(aura.gems[0].quality, Some(20));

    state.set_skill_group_full_dps(1, true)?;
    assert!(doc(&state)?.skill_sets[0].groups[1].include_in_full_dps);

    state.set_main_socket_group(2)?;
    assert_eq!(doc(&state)?.meta.main_socket_group, 2);

    state.remove_skill_group(0)?;
    assert_eq!(doc(&state)?.skill_sets[0].groups.len(), 1);
    assert_eq!(doc(&state)?.meta.main_socket_group, 1);

    assert!(matches!(
        state.set_main_socket_group(0),
        Err(AppError::InvalidInput(_))
    ));
    assert!(matches!(
        state.set_main_socket_group(5),
        Err(AppError::NotFound(_))
    ));
    assert!(matches!(
        state.remove_skill_group(5),
        Err(AppError::NotFound(_))
    ));
    Ok(())
}

#[test]
fn previews_node_toggle_without_mutating_build() -> TestResult {
    let mut state = state_with(POE1_BUILD)?;
    state.load_bundle(tests::bundle(Game::Poe1)?);

    let alloc = state.preview_node_toggle(2)?;
    assert!(alloc.allocated);
    assert_eq!(alloc.node_id, 2);
    assert!(
        alloc
            .deltas
            .iter()
            .any(|d| d.stat == "Str" && (d.delta - 10.0).abs() < 1e-6)
    );
    assert!(
        alloc
            .deltas
            .iter()
            .any(|d| d.stat == "Life" && (d.delta - 5.0).abs() < 1e-6)
    );
    assert_eq!(doc(&state)?.specs[0].nodes, vec![1]);

    state.toggle_passive_node(2)?;
    let unalloc = state.preview_node_toggle(2)?;
    assert!(!unalloc.allocated);
    assert!(
        unalloc
            .deltas
            .iter()
            .any(|d| d.stat == "Str" && (d.delta + 10.0).abs() < 1e-6)
    );
    assert_eq!(doc(&state)?.specs[0].nodes, vec![1, 2]);
    Ok(())
}

#[test]
fn preview_node_toggle_validates_bundle_and_node() -> TestResult {
    let mut state = state_with(POE1_BUILD)?;
    assert!(matches!(
        state.preview_node_toggle(2),
        Err(AppError::BundleNotLoaded(Game::Poe1))
    ));
    state.load_bundle(tests::bundle(Game::Poe1)?);
    assert!(matches!(
        state.preview_node_toggle(999),
        Err(AppError::NotFound(_))
    ));
    Ok(())
}
