//! Tests for build edits and export.

use pob_core::Game;
use pob_core::build_xml::{BuildDocument, ConfigInput};
use pob_core::codec::decode_share_code;

use super::*;

type TestResult = Result<(), Box<dyn std::error::Error>>;

/// Covers every section of the model, including text that needs escaping.
pub(super) const RICH_XML: &str = r#"<PathOfBuilding>
  <Build level="90" targetVersion="3_0" className="Marauder" ascendClassName="Juggernaut"
         mainSocketGroup="2" bandit="Alira" pantheonMajorGod="Soul of Lunaris"
         characterLevelAutoMode="true" viewMode="TREE">
    <PlayerStat stat="Life" value="4000"/>
  </Build>
  <Tree activeSpec="2">
    <Spec title="Leveling" classId="1" nodes="1,2"/>
    <Spec title="End &amp; game" treeVersion="3_30" classId="1" ascendClassId="2"
          nodes="1,2,3" masteryEffects="{3,100},{4,200}">
      <URL>https://example.com/tree</URL>
      <Sockets><Socket nodeId="9" itemId="1"/></Sockets>
      <Overrides>
        <Override nodeId="2" dn="Tattoo" icon="a.png">+1 to Strength
+2 to Dexterity</Override>
        <AttributeOverride strNodes="5" dexNodes="" intNodes="6,7"/>
      </Overrides>
      <WeaponSet1 nodes="8,9"/>
    </Spec>
  </Tree>
  <Skills activeSkillSet="1">
    <SkillSet id="1" title="Main">
      <Skill slot="Weapon 1" enabled="true" label="Cleave &lt;main&gt;" imbuedSupport="Cruelty"
             mainActiveSkill="2" includeInFullDPS="true">
        <Gem nameSpec="Cleave" skillId="Cleave" level="20" quality="5" enabled="true" count="2"/>
        <Gem nameSpec="Added Fire" level="1" enabled="false" enableGlobal1="false"
             enableGlobal2="true"/>
      </Skill>
      <Skill slot="Helmet" enabled="false"><Gem nameSpec="Vitality"/></Skill>
    </SkillSet>
  </Skills>
  <Items activeItemSet="1">
    <Item id="1" variant="2">Rarity: RARE
Doom "Bite" &amp; Co
Steel Ring
+10 to Strength<ModRange id="1" range="0.5"/></Item>
    <ItemSet id="1" title="Default" useSecondWeaponSet="true">
      <Slot name="Ring 1" itemId="1" active="true"/><Slot name="Ring 2" itemId="0"/>
    </ItemSet>
  </Items>
  <Config activeConfigSet="1">
    <ConfigSet id="1" title="Default">
      <Input name="enemyIsBoss" string="Pinnacle"/>
      <Input name="usePowerCharges" boolean="true"/>
      <Input name="enemyLevel" number="84.5"/>
      <Placeholder name="enemyLevel" number="83"/>
    </ConfigSet>
  </Config>
  <Notes>Line 1
Line 2 &lt;b&gt; &amp; more</Notes>
</PathOfBuilding>"#;

/// A `PoE` 2 spec with a chosen variant and attribute nodes of every kind of list.
const POE2_CHOICES_XML: &str = r#"<PathOfBuilding2><Build level="90" className="Ranger"/>
<Tree activeSpec="1"><Spec treeVersion="1_0" classId="2" ascendClassId="3" nodes="1,2,3,4">
  <Overrides>
    <VariantOverride nodeId="16433" effectId="57253"/>
    <AttributeOverride strNodes="2" dexNodes="" intNodes="3"><other id="4" dn="Cost Efficiency"/></AttributeOverride>
  </Overrides>
</Spec></Tree></PathOfBuilding2>"#;

const MINIMAL_XML: &str = r#"<PathOfBuilding2><Build level="10" className="Sorceress"/>
<Tree activeSpec="1"><Spec classId="1" nodes="1"/></Tree></PathOfBuilding2>"#;

pub(super) fn state_with(xml: &str) -> Result<BuildState, BuildError> {
    let mut state = BuildState::new();
    state.import_build(xml)?;
    Ok(state)
}

pub(super) fn doc(state: &BuildState) -> Result<&BuildDocument, BuildError> {
    state.active_build().ok_or(BuildError::NoActiveBuild)
}

pub(super) fn expected_export(state: &BuildState) -> Result<BuildDocument, BuildError> {
    let active = doc(state)?;
    Ok(export::prepared_export_document(
        active,
        state.game_data(active.game),
        state.evaluate_active_build(),
    ))
}

#[test]
fn toggles_passive_node_in_active_spec_only() -> TestResult {
    let mut state = state_with(RICH_XML)?;
    assert!(state.toggle_passive_node(20, 0)?);
    assert_eq!(doc(&state)?.specs[1].nodes, vec![1, 2, 3, 20]);
    assert_eq!(doc(&state)?.specs[0].nodes, vec![1, 2]);

    assert!(!state.toggle_passive_node(3, 0)?);
    assert_eq!(doc(&state)?.specs[1].nodes, vec![1, 2, 20]);
    assert_eq!(
        doc(&state)?.specs[1].mastery_effects,
        vec![(4, 200)],
        "unallocating a mastery drops its effect"
    );
    Ok(())
}

#[test]
fn rejects_unknown_passive_node_when_data_is_loaded() -> TestResult {
    let mut state = state_with(MINIMAL_XML)?;
    // The test game data has only node 1.
    state.load_game_data(tests::game_data(Game::Poe2)?);
    assert!(matches!(
        state.toggle_passive_node(99, 0),
        Err(BuildError::NotFound(_))
    ));
    assert!(state.toggle_passive_node(2, 0)?);
    assert!(!state.toggle_passive_node(2, 0)?);
    Ok(())
}

/// Tree `1 - 2 - 3 - 4` with the branch `2 - 5` and the mastery `6` at node 3. Node 1 is the
/// class start.
pub(super) fn tree_data(tree: serde_json::Value) -> Result<GameData, Box<dyn std::error::Error>> {
    let mut game_data = tests::game_data(Game::Poe1)?;
    game_data.tree = serde_json::from_value(tree)?;
    game_data
        .trees
        .insert("3_30".to_owned(), game_data.tree.clone());
    Ok(game_data)
}

fn chain_data() -> Result<GameData, Box<dyn std::error::Error>> {
    let node = |id: u32, kind: &str, edges: &[u32]| {
        serde_json::json!({
            "mastery_effect_ids": [], "unlock_nodes": [], "free_allocate": false,
            "id": id, "name": format!("n{id}"), "kind": kind, "out_edges": edges,
            "in_edges": [], "stats": [], "grant_passive_points": 0
        })
    };
    let tree = serde_json::json!({
        "mastery_effects": {},
        "game": "poe1", "tree_version": "3_30", "upstream_commit": "t", "groups": [],
        "classes": [{"id": 1, "name": "Marauder", "base_str": 1, "base_dex": 1, "base_int": 1,
                     "start_node": 1, "ascendancies": []}],
        "nodes": [
            node(1, "class_start", &[2]), node(2, "normal", &[3, 5]), node(3, "normal", &[4, 6]),
            node(4, "normal", &[]), node(5, "normal", &[]), node(6, "mastery", &[]),
        ]
    });
    tree_data(tree)
}

const CHAIN_BUILD: &str = r#"<PathOfBuilding><Build level="10" className="Marauder"/>
<Tree activeSpec="1"><Spec classId="1" treeVersion="3_30" nodes="1,2,3,4,5,6,99"
masteryEffects="{6,100}"/></Tree></PathOfBuilding>"#;

#[test]
fn unallocating_a_bridge_node_prunes_orphans_but_keeps_unknown_nodes() -> TestResult {
    let mut state = state_with(CHAIN_BUILD)?;
    state.load_game_data(chain_data()?);
    let preview = state.preview_node_toggle(3, 0)?;
    assert!(!preview.allocated);
    assert_eq!(preview.removed_nodes, vec![3, 4, 6]);
    assert_eq!(doc(&state)?.specs[0].nodes, vec![1, 2, 3, 4, 5, 6, 99]);

    assert!(!state.toggle_passive_node(3, 0)?);
    let spec = &doc(&state)?.specs[0];
    assert_eq!(
        spec.nodes,
        vec![1, 2, 5, 99],
        "4 and mastery 6 lose their link"
    );
    assert_eq!(spec.mastery_effects, [] as [(u32, u32); 0]);
    state.undo()?;
    assert_eq!(doc(&state)?.specs[0].nodes, vec![1, 2, 3, 4, 5, 6, 99]);
    Ok(())
}

#[test]
fn the_class_start_node_cannot_be_unallocated() -> TestResult {
    let mut state = state_with(CHAIN_BUILD)?;
    state.load_game_data(chain_data()?);
    assert!(matches!(
        state.toggle_passive_node(1, 0),
        Err(BuildError::InvalidInput(_))
    ));
    assert!(matches!(
        state.preview_node_toggle(1, 0),
        Err(BuildError::InvalidInput(_))
    ));
    assert_eq!(doc(&state)?.specs[0].nodes, vec![1, 2, 3, 4, 5, 6, 99]);
    assert!(!state.can_undo());
    Ok(())
}

#[test]
fn toggles_skill_group_and_gem() -> TestResult {
    let mut state = state_with(RICH_XML)?;
    assert!(!state.toggle_skill_group(0)?);
    assert!(state.toggle_skill_group(1)?);
    let groups = &doc(&state)?.skill_sets[0].groups;
    assert!(!groups[0].enabled && groups[1].enabled);

    assert!(state.toggle_gem(0, 1)?);
    assert!(!state.toggle_gem(0, 0)?);
    let gems = &doc(&state)?.skill_sets[0].groups[0].gems;
    assert!(!gems[0].enabled && gems[1].enabled);
    Ok(())
}

#[test]
fn rejects_out_of_range_indexes() -> TestResult {
    let mut state = state_with(RICH_XML)?;
    assert!(matches!(
        state.toggle_skill_group(2),
        Err(BuildError::NotFound(_))
    ));
    assert!(matches!(
        state.toggle_gem(0, 2),
        Err(BuildError::NotFound(_))
    ));
    assert!(matches!(
        state.toggle_gem(5, 0),
        Err(BuildError::NotFound(_))
    ));
    Ok(())
}

#[test]
fn sets_config_inputs_by_updating_or_appending() -> TestResult {
    let mut state = state_with(RICH_XML)?;
    state.set_config_bool("usePowerCharges".to_owned(), false)?;
    state.set_config_number("enemyLevel".to_owned(), 90.0)?;
    state.set_config_bool("conditionUsingFlask".to_owned(), true)?;

    let set = &doc(&state)?.config_sets[0];
    assert_eq!(set.inputs.len(), 4);
    assert_eq!(
        set.inputs[1],
        ConfigInput::Bool {
            name: "usePowerCharges".to_owned(),
            value: false
        }
    );
    assert_eq!(
        set.inputs[2],
        ConfigInput::Number {
            name: "enemyLevel".to_owned(),
            value: 90.0
        }
    );
    assert_eq!(set.inputs[3].name(), "conditionUsingFlask");
    assert_eq!(set.placeholders.len(), 1, "placeholders stay unchanged");
    Ok(())
}

fn text_input<'a>(set: &'a pob_core::build_xml::ConfigSet, name: &str) -> Option<&'a str> {
    set.inputs.iter().find_map(|input| match input {
        ConfigInput::Text { name: n, value } if n == name => Some(value.as_str()),
        _ => None,
    })
}

#[test]
fn sets_text_config_inputs_by_updating_or_appending() -> TestResult {
    let mut state = state_with(RICH_XML)?;
    state.set_config_text("enemyIsBoss", "Uber")?;
    state.set_config_text("customNote", "+1 \"a\" & <b>\n+2")?;

    let set = &doc(&state)?.config_sets[0];
    assert_eq!(set.inputs.len(), 4);
    assert_eq!(text_input(set, "enemyIsBoss"), Some("Uber"));
    assert_eq!(set.inputs[0].name(), "enemyIsBoss", "position stays");
    assert_eq!(text_input(set, "customNote"), Some("+1 \"a\" & <b>\n+2"));
    let xml = state.export_build_xml()?;
    assert!(xml.contains("string=\"+1 &quot;a&quot; &amp; &lt;b&gt;\n+2\""));
    assert!(!xml.contains("&#10;"));
    let reparsed = BuildDocument::parse(&xml)?;
    assert_eq!(reparsed, expected_export(&state)?);
    assert!(matches!(
        state.set_config_text(" ", "x"),
        Err(BuildError::InvalidInput(_))
    ));
    Ok(())
}

#[test]
fn other_text_inputs_keep_custom_modifier_blocks() -> TestResult {
    let xml = r#"<PathOfBuilding><Build level="10" className="Marauder"/>
<Config activeConfigSet="1"><ConfigSet id="1">
<CustomModifierBlock title="A" enabled="true">+10 to Strength</CustomModifierBlock>
</ConfigSet></Config></PathOfBuilding>"#;
    let mut state = state_with(xml)?;
    state.set_config_text("enemyIsBoss", "Uber")?;
    let set = &doc(&state)?.config_sets[0];
    assert_eq!(set.custom_modifier_blocks.len(), 1);
    assert_eq!(
        set.effective_custom_mods().as_deref(),
        Some("+10 to Strength")
    );
    Ok(())
}

#[test]
fn text_config_edit_falls_back_to_first_config_set() -> TestResult {
    let xml = r#"<PathOfBuilding><Build level="10" className="Marauder"/>
<Config activeConfigSet="9"><ConfigSet id="1"><Input name="a" string="x"/></ConfigSet>
<ConfigSet id="2"/></Config></PathOfBuilding>"#;
    let mut state = state_with(xml)?;
    state.set_config_text("enemyIsBoss", "Boss")?;
    let sets = &doc(&state)?.config_sets;
    assert_eq!(text_input(&sets[0], "enemyIsBoss"), Some("Boss"));
    assert_eq!(sets[1].inputs, [] as [ConfigInput; 0]);
    Ok(())
}

#[test]
fn text_config_edit_creates_config_set_and_needs_a_build() -> TestResult {
    let mut state = state_with(MINIMAL_XML)?;
    state.set_config_text("enemyIsBoss", "Uber")?;
    assert_eq!(doc(&state)?.config_sets.len(), 1);
    assert!(matches!(
        BuildState::new().set_config_text("a", "b"),
        Err(BuildError::NoActiveBuild)
    ));
    Ok(())
}

#[test]
fn creates_config_set_when_build_has_none() -> TestResult {
    let mut state = state_with(MINIMAL_XML)?;
    state.set_config_bool("usePowerCharges".to_owned(), true)?;
    assert_eq!(doc(&state)?.config_sets.len(), 1);
    assert_eq!(doc(&state)?.config_sets[0].id, 1);
    Ok(())
}

#[test]
fn rejects_invalid_config_values() -> TestResult {
    let mut state = state_with(MINIMAL_XML)?;
    for value in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        assert!(matches!(
            state.set_config_number("enemyLevel".to_owned(), value),
            Err(BuildError::InvalidInput(_))
        ));
    }
    assert!(matches!(
        state.set_config_bool(" ".to_owned(), true),
        Err(BuildError::InvalidInput(_))
    ));
    assert_eq!(
        doc(&state)?.config_sets,
        [] as [pob_core::build_xml::ConfigSet; 0]
    );
    Ok(())
}

#[test]
fn updates_and_clears_notes() -> TestResult {
    let mut state = state_with(RICH_XML)?;
    state.update_notes("New <notes>".to_owned())?;
    assert_eq!(doc(&state)?.notes.as_deref(), Some("New <notes>"));
    state.update_notes("  \n".to_owned())?;
    assert_eq!(doc(&state)?.notes, None);
    Ok(())
}

#[test]
fn edits_and_exports_need_an_active_build() {
    let mut state = BuildState::new();
    assert!(matches!(
        state.toggle_passive_node(1, 0),
        Err(BuildError::NoActiveBuild)
    ));
    assert!(matches!(
        state.toggle_skill_group(0),
        Err(BuildError::NoActiveBuild)
    ));
    assert!(matches!(
        state.set_config_bool("a".to_owned(), true),
        Err(BuildError::NoActiveBuild)
    ));
    assert!(matches!(
        state.update_notes(String::new()),
        Err(BuildError::NoActiveBuild)
    ));
    assert!(matches!(
        state.export_build_xml(),
        Err(BuildError::NoActiveBuild)
    ));
    assert!(matches!(
        state.export_build_share_code(),
        Err(BuildError::NoActiveBuild)
    ));
}

#[test]
fn exported_xml_round_trips_through_parse() -> TestResult {
    for xml in [RICH_XML, POE2_CHOICES_XML, MINIMAL_XML] {
        let state = state_with(xml)?;
        let raw_xml = export::build_to_xml(doc(&state)?, None);
        assert_eq!(BuildDocument::parse(&raw_xml)?, *doc(&state)?, "{raw_xml}");
        let exported = state.export_build_xml()?;
        assert_eq!(
            BuildDocument::parse(&exported)?,
            expected_export(&state)?,
            "{exported}"
        );
    }
    Ok(())
}

/// Imports the build, exports it, and returns the gems of the first group of the exported XML.
fn exported_gems(
    xml: &str,
) -> Result<(Vec<pob_core::build_xml::GemSpec>, String), Box<dyn std::error::Error>> {
    let exported = state_with(xml)?.export_build_xml()?;
    let gems = BuildDocument::parse(&exported)?.skill_sets[0].groups[0]
        .gems
        .clone();
    Ok((gems, exported))
}

#[test]
fn exported_xml_round_trips_gem_corruption() -> TestResult {
    let xml = r#"<PathOfBuilding2><Build level="1" className="Witch"/>
        <Skills activeSkillSet="1"><SkillSet id="1"><Skill enabled="true">
            <Gem nameSpec="Spark" level="20" corruptLevel="1" corrupted="true"/>
            <Gem nameSpec="Arc" level="19" corruptLevel="-1" corrupted="true"/>
            <Gem nameSpec="Comet" level="18" corrupted="true"/>
            <Gem nameSpec="Frost" level="17"/>
        </Skill></SkillSet></Skills></PathOfBuilding2>"#;
    let (gems, exported) = exported_gems(xml)?;
    let read: Vec<_> = gems
        .iter()
        .map(|g| (g.corrupted, g.corrupt_level))
        .collect();
    assert_eq!(
        read,
        [(true, 1), (true, -1), (true, 0), (false, 0)],
        "{exported}"
    );
    Ok(())
}

#[test]
fn exported_xml_round_trips_gem_skill_part() -> TestResult {
    let xml = r#"<PathOfBuilding><Build level="1" className="Marauder"/>
        <Skills activeSkillSet="1"><SkillSet id="1"><Skill enabled="true">
            <Gem nameSpec="Tornado" skillId="TornadoAlt" level="20" skillPart="3"/>
            <Gem nameSpec="Frost" level="17"/>
        </Skill></SkillSet></Skills></PathOfBuilding>"#;
    let (gems, exported) = exported_gems(xml)?;
    let read: Vec<_> = gems.iter().map(|g| g.skill_part).collect();
    assert_eq!(read, [Some(3), None], "{exported}");
    assert_eq!(exported.matches("skillPart").count(), 1, "{exported}");
    Ok(())
}

#[test]
fn exported_xml_round_trips_custom_modifier_blocks() -> TestResult {
    let xml = r#"<PathOfBuilding><Build level="10" className="Marauder"/>
<Tree activeSpec="1"><Spec classId="1" nodes="1"/></Tree>
<Config activeConfigSet="1"><ConfigSet id="1">
<CustomModifierBlock title="A &amp; B" enabled="true">+10 to Strength
&lt;b&gt; +5 to Dexterity</CustomModifierBlock>
<CustomModifierBlock title="Off" enabled="false">+99 to Intelligence</CustomModifierBlock>
<CustomModifierBlock/>
</ConfigSet></Config></PathOfBuilding>"#;
    let state = state_with(xml)?;
    let blocks = &doc(&state)?.config_sets[0].custom_modifier_blocks;
    assert_eq!(blocks.len(), 3);
    let exported = state.export_build_xml()?;
    assert!(exported.contains("<CustomModifierBlock title=\"Off\" enabled=\"false\">"));
    assert_eq!(
        BuildDocument::parse(&exported)?,
        expected_export(&state)?,
        "{exported}"
    );
    Ok(())
}

#[test]
fn exported_xml_keeps_edits() -> TestResult {
    let mut state = state_with(RICH_XML)?;
    state.toggle_passive_node(20, 0)?;
    state.toggle_gem(0, 1)?;
    state.set_config_number("enemyLevel".to_owned(), 90.0)?;
    state.update_notes("Edited".to_owned())?;

    let reparsed = BuildDocument::parse(&state.export_build_xml()?)?;
    assert_eq!(reparsed, expected_export(&state)?);
    assert!(reparsed.specs[1].nodes.contains(&20));
    assert_eq!(reparsed.notes.as_deref(), Some("Edited"));
    Ok(())
}

#[test]
fn share_code_decodes_to_the_exported_xml_and_imports_back() -> TestResult {
    let state = state_with(RICH_XML)?;
    let code = state.export_build_share_code()?;
    assert_eq!(decode_share_code(&code)?, state.export_build_xml()?);

    let mut other = BuildState::new();
    other.import_build(&code)?;
    assert_eq!(*doc(&other)?, expected_export(&state)?);
    Ok(())
}

#[test]
fn exported_xml_round_trips_stat_set_indexes() -> TestResult {
    let poe2_xml = r#"<PathOfBuilding2>
  <Build level="80" className="Huntress"/>
  <Tree activeSpec="1"><Spec classId="1" nodes="1"/></Tree>
  <Skills activeSkillSet="1">
    <SkillSet id="1">
      <Skill enabled="true">
        <Gem nameSpec="Blood Hunt" skillId="BloodHuntPlayer" level="18" quality="10" enabled="true" count="1">
          <StatSetIndex grantedEffect="BloodHuntPlayer" index="2"/>
          <StatSetIndex grantedEffect="BloodHuntSecondary" index="3"/>
        </Gem>
      </Skill>
    </SkillSet>
  </Skills>
</PathOfBuilding2>"#;
    let state = state_with(poe2_xml)?;
    let exported = state.export_build_xml()?;
    assert!(
        exported.contains("<StatSetIndex grantedEffect=\"BloodHuntPlayer\" index=\"2\"/>"),
        "{exported}"
    );
    assert_eq!(BuildDocument::parse(&exported)?, expected_export(&state)?);
    Ok(())
}
