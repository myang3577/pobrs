//! Tests for header, item, skill group, gem edits, and node hover diff preview.

use pob_core::Game;
use pob_core::build_xml::{BuildDocument, ConfigInput};

use crate::GemPick;
use crate::tests::edit::{doc, state_with};
use crate::*;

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
    state.load_game_data(tests::game_data(Game::Poe1)?);
    state.set_build_header(
        Some(150),
        "Witch",
        Some("Necromancer"),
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
    let summary = state
        .session_status()
        .active_build
        .ok_or("missing summary")?;
    assert_eq!(summary.level, 100);
    assert_eq!(summary.class_name.as_deref(), Some("Witch"));

    state.set_build_header(Some(0), "Marauder", None, Some("None".to_owned()))?;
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
        poe1.set_build_header(Some(50), " ", None, None),
        Err(BuildError::InvalidInput(_))
    ));
    assert!(matches!(
        poe1.set_build_header(Some(50), "Marauder", None, Some("Bob".to_owned())),
        Err(BuildError::InvalidInput(_))
    ));

    let mut poe2 = state_with(POE2_BUILD)?;
    poe2.set_build_header(Some(45), "Monk", Some("Invoker"), Some("Alira".to_owned()))?;
    assert_eq!(doc(&poe2)?.meta.bandit, None);
    Ok(())
}

#[test]
fn equips_and_unequips_items_and_recalculates() -> TestResult {
    let mut state = state_with(POE1_BUILD)?;
    state.load_game_data(tests::game_data(Game::Poe1)?);
    let before = evaluate_build(
        doc(&state)?,
        state.game_data(Game::Poe1).ok_or("no game data")?,
    )?;

    state.equip_custom_item(
        "Ring 2",
        "Rarity: RARE\nBlood Band\nRuby Ring\n+30 to Strength",
    )?;
    assert_eq!(doc(&state)?.items.len(), 2);
    assert_eq!(doc(&state)?.item_sets[0].slots.len(), 2);

    let after = evaluate_build(
        doc(&state)?,
        state.game_data(Game::Poe1).ok_or("no game data")?,
    )?;
    assert!(after.stat("Str") > before.stat("Str"));

    state.unequip_slot("Ring 2")?;
    let cleared = evaluate_build(
        doc(&state)?,
        state.game_data(Game::Poe1).ok_or("no game data")?,
    )?;
    assert_eq!(cleared.stat("Str"), before.stat("Str"));
    assert!(matches!(
        state.unequip_slot("Belt"),
        Err(BuildError::NotFound(_))
    ));
    Ok(())
}

#[test]
fn update_item_text_preserves_variant_and_mod_ranges_and_undoes() -> TestResult {
    let xml = r#"<PathOfBuilding><Build level="30" className="Marauder"/>
<Tree activeSpec="1"><Spec classId="1" nodes="1"/></Tree>
<Items activeItemSet="1">
<Item id="7" variant="2" variantAlt="3">Rarity: UNIQUE
Test Ring
Iron Ring
+10 to Strength<ModRange id="1" range="0.5"/></Item>
<ItemSet id="1"><Slot name="Ring 1" itemId="7" active="true"/></ItemSet>
</Items></PathOfBuilding>"#;
    let mut state = state_with(xml)?;
    state.update_item_text(
        "Ring 1",
        "Rarity: UNIQUE\nTest Ring\nIron Ring\n+25 to Strength",
    )?;
    let item = &doc(&state)?.items[0];
    assert_eq!(item.id, 7);
    assert_eq!(item.variant, Some(2));
    assert_eq!(item.variant_alt, Some(3));
    assert_eq!(item.mod_ranges.len(), 1);
    assert_eq!(item.mod_ranges[0].id, 1);
    assert!((item.mod_ranges[0].range - 0.5).abs() < f64::EPSILON);
    assert!(item.text.contains("+25 to Strength"));

    assert!(matches!(
        state.update_item_text(" ", "text"),
        Err(BuildError::InvalidInput(_))
    ));
    assert!(matches!(
        state.update_item_text("Ring 1", " "),
        Err(BuildError::InvalidInput(_))
    ));
    assert!(matches!(
        state.update_item_text("Belt", "Rarity: RARE\nBelt"),
        Err(BuildError::NotFound(_))
    ));

    state.undo()?;
    assert!(doc(&state)?.items[0].text.contains("+10 to Strength"));
    Ok(())
}

#[test]
fn update_gem_sets_level_and_quality_validates_and_undoes() -> TestResult {
    let xml = r#"<PathOfBuilding><Build level="30" className="Marauder"/>
<Tree activeSpec="1"><Spec classId="1" nodes="1"/></Tree>
<Skills activeSkillSet="1"><SkillSet id="1"><Skill enabled="true">
<Gem nameSpec="Cleave" enabled="true"/>
</Skill></SkillSet></Skills></PathOfBuilding>"#;
    let mut state = state_with(xml)?;
    let patch = |level, quality| GemUpdate {
        level,
        quality,
        ..GemUpdate::default()
    };
    // Editing only quality on a gem with omitted level preserves `level: None`.
    state.update_gem(0, 0, patch(None, Some(20)))?;
    let gem = &doc(&state)?.skill_sets[0].groups[0].gems[0];
    assert_eq!((gem.level, gem.quality), (None, Some(20)));

    // Back-to-back level then quality edits preserve both values.
    state.update_gem(0, 0, patch(Some(21), None))?;
    state.update_gem(0, 0, patch(None, Some(15)))?;
    let gem = &doc(&state)?.skill_sets[0].groups[0].gems[0];
    assert_eq!((gem.level, gem.quality), (Some(21), Some(15)));

    for (group, gem, level, quality) in [
        (0, 0, None, None),
        (0, 0, Some(0), None),
        (0, 0, Some(41), None),
        (0, 0, None, Some(101)),
    ] {
        assert!(matches!(
            state.update_gem(group, gem, patch(level, quality)),
            Err(BuildError::InvalidInput(_))
        ));
    }
    assert!(matches!(
        state.update_gem(0, 3, patch(Some(20), None)),
        Err(BuildError::NotFound(_))
    ));
    assert!(matches!(
        state.update_gem(9, 0, patch(Some(20), None)),
        Err(BuildError::NotFound(_))
    ));

    state.undo()?;
    let gem = &doc(&state)?.skill_sets[0].groups[0].gems[0];
    assert_eq!((gem.level, gem.quality), (Some(21), Some(20)));
    Ok(())
}

#[test]
fn manages_skill_groups_gems_full_dps_and_main_socket_group() -> TestResult {
    let mut state = state_with(POE1_BUILD)?;
    state.add_skill_group(Some("Aura".to_owned()), Some("Helmet".to_owned()))?;
    assert_eq!(doc(&state)?.skill_sets[0].groups.len(), 2);

    state.add_gem(1, &GemPick::named("Determination"))?;
    let aura = &doc(&state)?.skill_sets[0].groups[1];
    assert_eq!(aura.gems.len(), 1);
    assert_eq!(aura.gems[0].name_spec, "Determination");
    // The default level and quality of the Gem Options of a new build.
    assert_eq!(aura.gems[0].level, Some(20));
    assert_eq!(aura.gems[0].quality, Some(0));
    // Upstream `SkillsTab.lua:846` enables the second global effect of new gems.
    assert!(aura.gems[0].enable_global1 && aura.gems[0].enable_global2);

    state.set_skill_group_full_dps(1, true)?;
    assert!(doc(&state)?.skill_sets[0].groups[1].include_in_full_dps);

    state.set_main_socket_group(2)?;
    assert_eq!(doc(&state)?.meta.main_socket_group, 2);

    state.remove_skill_group(0)?;
    assert_eq!(doc(&state)?.skill_sets[0].groups.len(), 1);
    assert_eq!(doc(&state)?.meta.main_socket_group, 1);

    assert!(matches!(
        state.set_main_socket_group(0),
        Err(BuildError::InvalidInput(_))
    ));
    assert!(matches!(
        state.set_main_socket_group(5),
        Err(BuildError::NotFound(_))
    ));
    assert!(matches!(
        state.remove_skill_group(5),
        Err(BuildError::NotFound(_))
    ));
    Ok(())
}

#[test]
fn previews_node_toggle_without_mutating_build() -> TestResult {
    let mut state = state_with(POE1_BUILD)?;
    state.load_game_data(tests::game_data(Game::Poe1)?);

    let alloc = state.preview_node_toggle(2, 0)?;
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

    state.toggle_passive_node(2, 0)?;
    let unalloc = state.preview_node_toggle(2, 0)?;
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
fn preview_node_toggle_validates_game_data_and_node() -> TestResult {
    let mut state = state_with(POE1_BUILD)?;
    assert!(matches!(
        state.preview_node_toggle(2, 0),
        Err(BuildError::GameDataNotLoaded(Game::Poe1))
    ));
    state.load_game_data(tests::game_data(Game::Poe1)?);
    assert!(matches!(
        state.preview_node_toggle(999, 0),
        Err(BuildError::NotFound(_))
    ));
    Ok(())
}

#[test]
fn set_build_header_validates_loaded_tree_and_preserves_ids_when_unchanged() -> TestResult {
    let mut state = state_with(POE1_BUILD)?;
    // Without loaded game data, changing only level preserves tree IDs.
    state.set_build_header(
        Some(40),
        "Marauder",
        Some("Juggernaut"),
        Some("Alira".to_owned()),
    )?;
    assert_eq!(doc(&state)?.specs[0].class_id, Some(1));

    // Changing class without game data clears tree IDs.
    state.set_build_header(Some(40), "Witch", None, None)?;
    assert_eq!(doc(&state)?.specs[0].class_id, None);
    assert_eq!(doc(&state)?.specs[0].ascend_class_id, None);

    // With game data loaded, unknown class/ascendancy return InvalidInput without mutating state.
    state.load_game_data(tests::game_data(Game::Poe1)?);
    state.set_build_header(Some(55), "marauder", Some("juggernaut"), None)?;
    assert_eq!(doc(&state)?.meta.class_name.as_deref(), Some("Marauder"));
    assert_eq!(
        doc(&state)?.meta.ascend_class_name.as_deref(),
        Some("Juggernaut")
    );
    assert!(matches!(
        state.set_build_header(Some(70), "NotAClass", None, None),
        Err(BuildError::InvalidInput(_))
    ));
    assert!(matches!(
        state.set_build_header(Some(70), "Marauder", Some("NotAnAsc"), None),
        Err(BuildError::InvalidInput(_))
    ));
    assert_eq!(doc(&state)?.meta.level, 55);
    assert_eq!(doc(&state)?.meta.class_name.as_deref(), Some("Marauder"));
    assert_eq!(doc(&state)?.specs[0].class_id, Some(1));
    Ok(())
}

#[test]
fn set_build_header_updates_poe2_internal_ids_and_syncs_fallback_bandit() -> TestResult {
    let poe2_xml = r#"<PathOfBuilding2>
  <Build level="10" className="Sorceress" ascendClassName="Stormweaver" mainSocketGroup="1"/>
  <Tree activeSpec="1">
    <Spec classId="1" ascendClassId="1" classInternalId="1" ascendancyInternalId="Sorceress1" nodes="1"/>
  </Tree>
</PathOfBuilding2>"#;
    let mut poe2 = state_with(poe2_xml)?;
    poe2.load_game_data(tests::game_data(Game::Poe2)?);
    // Changing level only preserves ascendancyInternalId.
    poe2.set_build_header(Some(20), "Sorceress", Some("Stormweaver"), None)?;
    assert_eq!(doc(&poe2)?.specs[0].class_internal_id, Some(1));
    assert_eq!(
        doc(&poe2)?.specs[0].ascendancy_internal_id.as_deref(),
        Some("Sorceress1")
    );
    // Changing class updates classInternalId and clears stale ascendancyInternalId.
    poe2.set_build_header(Some(20), "Monk", Some("Invoker"), None)?;
    assert_eq!(doc(&poe2)?.specs[0].class_id, Some(8));
    assert_eq!(doc(&poe2)?.specs[0].class_internal_id, Some(8));
    assert_eq!(doc(&poe2)?.specs[0].ascendancy_internal_id, None);

    // Fallback config set when activeConfigSet does not match id=1.
    let fallback_xml = r#"<PathOfBuilding>
  <Build level="30" className="Marauder" mainSocketGroup="1"/>
  <Tree activeSpec="1"><Spec classId="1" nodes="1"/></Tree>
  <Config activeConfigSet="99">
    <ConfigSet id="1"><Input name="bandit" string="Alira"/></ConfigSet>
  </Config>
</PathOfBuilding>"#;
    let mut poe1 = state_with(fallback_xml)?;
    poe1.set_build_header(Some(30), "Marauder", None, Some("Kraityn".to_owned()))?;
    assert_eq!(
        doc(&poe1)?.config_sets[0].inputs[0],
        ConfigInput::Text {
            name: "bandit".to_owned(),
            value: "Kraityn".to_owned(),
        }
    );
    Ok(())
}

#[test]
fn diff_outputs_skips_one_sided_total_ehp() -> TestResult {
    let display = pob_fixtures::display(Game::Poe1)?;
    let mut before = UnifiedCalcOutput::poe1_stats([("Life", 1000.0), ("TotalEHP", 50_000.0)]);
    let mut after = UnifiedCalcOutput::poe1_stats([("Life", 1100.0)]);
    let diff = evaluate::diff_outputs(2, true, Vec::new(), &display, (&before, &after));
    assert!(diff.deltas.iter().any(|d| d.stat == "Life"));
    assert!(
        !diff.deltas.iter().any(|d| d.stat == "TotalEHP"),
        "one-sided omitted TotalEHP should be skipped"
    );

    after.stats.insert("TotalEHP".to_owned(), f64::INFINITY);
    let diff_inf = evaluate::diff_outputs(2, true, Vec::new(), &display, (&before, &after));
    assert!(
        diff_inf
            .deltas
            .iter()
            .any(|d| d.stat == "TotalEHP" && d.after == f64::INFINITY)
    );

    before.stats.insert("TotalEHP".to_owned(), 40_000.0);
    after.stats.insert("TotalEHP".to_owned(), 50_000.0);
    let diff_finite = evaluate::diff_outputs(2, true, Vec::new(), &display, (&before, &after));
    assert!(
        diff_finite
            .deltas
            .iter()
            .any(|d| d.stat == "TotalEHP" && (d.delta - 10_000.0).abs() < 1e-6)
    );
    Ok(())
}

#[test]
fn allocates_passive_nodes_idempotently_and_rejects_unknown_ids_before_mutating() -> TestResult {
    let mut state = state_with(POE1_BUILD)?;
    state.load_game_data(tests::game_data(Game::Poe1)?);

    state.allocate_passive_nodes(&[1, 2, 2], 0)?;
    assert_eq!(doc(&state)?.specs[0].nodes, vec![1, 2]);
    state.allocate_passive_nodes(&[2], 0)?;
    assert_eq!(doc(&state)?.specs[0].nodes, vec![1, 2]);

    state.toggle_passive_node(2, 0)?;
    assert!(matches!(
        state.allocate_passive_nodes(&[2, 999], 0),
        Err(BuildError::NotFound(_))
    ));
    assert_eq!(
        doc(&state)?.specs[0].nodes,
        vec![1],
        "no partial allocation"
    );
    Ok(())
}

#[test]
fn previews_nodes_allocation_without_mutating_build() -> TestResult {
    let mut state = state_with(POE1_BUILD)?;
    assert!(matches!(
        state.preview_nodes_allocation(&[1, 2], 0),
        Err(BuildError::GameDataNotLoaded(Game::Poe1))
    ));
    state.load_game_data(tests::game_data(Game::Poe1)?);

    let preview = state.preview_nodes_allocation(&[1, 2], 0)?;
    assert!(preview.allocated);
    assert_eq!(preview.node_id, 2);
    assert!(
        preview
            .deltas
            .iter()
            .any(|d| d.stat == "Str" && (d.delta - 10.0).abs() < 1e-6)
    );
    assert_eq!(doc(&state)?.specs[0].nodes, vec![1]);

    assert!(matches!(
        state.preview_nodes_allocation(&[], 0),
        Err(BuildError::InvalidInput(_))
    ));
    assert!(matches!(
        state.preview_nodes_allocation(&[2, 999], 0),
        Err(BuildError::NotFound(_))
    ));
    Ok(())
}

#[test]
fn new_build_creates_clean_level_one_build_for_each_game() -> TestResult {
    let mut state = state_with(POE1_BUILD)?;
    state.new_build(Game::Poe2)?;
    assert_eq!(state.active_game(), Game::Poe2);
    let fresh = doc(&state)?;
    assert_eq!(fresh.game, Game::Poe2);
    assert_eq!(fresh.meta.level, 1);
    assert_eq!(fresh.meta.class_name.as_deref(), Some("Warrior"));
    assert_eq!(fresh.specs[0].tree_version.as_deref(), Some("1_0"));
    assert_eq!(
        fresh.specs[0].nodes,
        Vec::<u32>::new(),
        "no class start without game data"
    );
    assert_eq!(fresh.skill_sets[0].groups, Vec::new());
    assert!(fresh.items.is_empty() && fresh.item_sets[0].slots.is_empty());
    assert_eq!(fresh.config_sets[0].inputs, Vec::new());
    assert_eq!(
        state.session_status().active_build.map(|build| build.level),
        Some(1)
    );

    state.new_build(Game::Poe1)?;
    assert_eq!(state.active_game(), Game::Poe1);
    let fresh = doc(&state)?;
    assert_eq!(fresh.game, Game::Poe1);
    assert_eq!(fresh.meta.class_name.as_deref(), Some("Marauder"));
    assert_eq!(fresh.specs[0].tree_version.as_deref(), Some("3_30"));
    assert_eq!(fresh.specs[0].class_id, Some(1));

    let exported = state.export_build_xml()?;
    assert_eq!(
        BuildDocument::parse(&exported)?,
        super::edit::expected_export(&state)?
    );
    Ok(())
}

#[test]
fn new_build_uses_loaded_tree_version_and_class_id() -> TestResult {
    let mut state = BuildState::new();
    state.load_game_data(tests::game_data(Game::Poe1)?);
    state.new_build(Game::Poe1)?;
    let spec = &doc(&state)?.specs[0];
    assert_eq!(spec.tree_version.as_deref(), Some("3_30"));
    assert_eq!(spec.class_id, Some(1));
    assert_eq!(spec.nodes, vec![1], "the class start node is allocated");
    let preview = state.preview_nodes_allocation(&[2], 0)?;
    assert!(preview.deltas.iter().any(|d| d.stat == "Str"));
    Ok(())
}
