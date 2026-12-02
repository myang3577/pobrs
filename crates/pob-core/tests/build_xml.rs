//! Integration tests for the build XML parser and the share-code codec.

use pob_core::Game;
use pob_core::build_xml::{BuildDocument, BuildXmlError, ConfigInput};
use pob_core::codec::{decode_share_code, encode_share_code};

const POE1_SMOKE: &str = include_str!("fixtures/poe1_smoke.xml");

const POE2_LEGACY: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<PathOfBuilding2>
  <Build level="90" targetVersion="0_1" className="Witch" ascendClassName="Infernalist"
      mainSkillIndex="2" mainSocketGroup="1" characterLevelAutoMode="true"/>
  <Tree activeSpec="2">
    <Spec title="A" treeVersion="0_1" classId="3" ascendClassId="1" classInternalId="5"
        ascendancyInternalId="Witch1" nodes="10, 20,30" masteryEffects="{1,2}, {3,4}">
      <WeaponSet1 nodes="10,20"/>
      <Overrides>
        <AttributeOverride strNodes="1,2" dexNodes="" intNodes="3"/>
      </Overrides>
    </Spec>
    <Spec title="B" classId="3" ascendClassId="0"/>
  </Tree>
  <Skills>
    <Skill slot="Helmet" enabled="true" mainActiveSkill="2">
      <Gem nameSpec="Fireball" skillId="Fireball" level="20" quality="10"/>
    </Skill>
  </Skills>
  <Items>
    <Item id="1" variant="2" variantAlt="3">
      Rarity: RARE
      Doom Crown
      <ModRange id="1" range="0.25"/>
    </Item>
    <Slot name="Helmet" itemId="1" active="true"/>
  </Items>
  <Config>
    <Input string="Pinnacle" name="enemyIsBoss"/>
    <Input boolean="false" name="usePowerCharges"/>
    <Placeholder number="84.5" name="enemyLevel"/>
  </Config>
  <Notes>Line &amp; text</Notes>
</PathOfBuilding2>"#;

type TestResult = Result<(), Box<dyn std::error::Error>>;

fn parse(xml: &str) -> Result<BuildDocument, BuildXmlError> {
    BuildDocument::parse(xml)
}

#[test]
fn parses_poe1_smoke_build() -> TestResult {
    let doc = parse(POE1_SMOKE)?;
    assert_eq!(doc.game, Game::Poe1);
    let meta = &doc.meta;
    assert_eq!(meta.level, 100);
    assert_eq!(meta.target_version.as_deref(), Some("3_0"));
    assert_eq!(meta.class_name.as_deref(), Some("Marauder"));
    assert_eq!(meta.ascend_class_name.as_deref(), Some("Chieftain"));
    assert_eq!(meta.main_socket_group, 4);
    assert_eq!(meta.bandit.as_deref(), Some("Eramir"));
    assert_eq!(meta.pantheon_major_god.as_deref(), Some("Lunaris"));
    assert_eq!(meta.pantheon_minor_god.as_deref(), Some("Garukhan"));
    assert_eq!(meta.view_mode.as_deref(), Some("IMPORT"));
    assert!(!meta.character_level_auto_mode);
    assert_eq!(meta.player_stats.len(), 4);
    assert_eq!(
        meta.player_stats.get("Speed").map(String::as_str),
        Some("6.6356024922118")
    );
    assert_eq!(doc.notes, None);
    Ok(())
}

#[test]
fn parses_poe1_tree_spec() -> TestResult {
    let doc = parse(POE1_SMOKE)?;
    assert_eq!((doc.active_spec, doc.specs.len()), (1, 1));
    let spec = &doc.specs[0];
    assert_eq!(spec.tree_version.as_deref(), Some("3_28"));
    assert_eq!(spec.class_id, Some(1));
    assert_eq!(spec.ascend_class_id, Some(3));
    assert_eq!(spec.secondary_ascend_class_id, 8);
    assert_eq!(spec.nodes.first(), Some(&39841));
    assert_eq!(spec.mastery_effects.len(), 4);
    assert_eq!(spec.mastery_effects[0], (4492, 5356));
    assert_eq!(spec.sockets.len(), 3);
    assert_eq!(spec.sockets.get(&64583), Some(&22));
    assert_eq!(spec.overrides.len(), 3);
    let tattoo = &spec.overrides[0];
    assert_eq!(tattoo.node_id, 3644);
    assert_eq!(
        tattoo.name.as_deref(),
        Some("Honoured Tattoo of the Tuatara")
    );
    assert_eq!(tattoo.lines, ["+4 to all Attributes"]);
    assert!(
        spec.url
            .as_deref()
            .is_some_and(|u| u.starts_with("https://"))
    );
    Ok(())
}

#[test]
fn parses_poe1_skills_items_and_config() -> TestResult {
    let doc = parse(POE1_SMOKE)?;
    assert_eq!((doc.active_skill_set, doc.skill_sets.len()), (1, 1));
    let groups = &doc.skill_sets[0].groups;
    assert_eq!(groups.len(), 6);
    assert_eq!(groups[0].slot.as_deref(), Some("Helmet"));
    assert!(groups[0].enabled && !groups[0].include_in_full_dps);
    let gem = &groups[0].gems[0];
    assert_eq!(gem.name_spec, "Leap Slam");
    assert_eq!(gem.skill_id.as_deref(), Some("LeapSlam"));
    assert_eq!(
        gem.gem_id.as_deref(),
        Some("Metadata/Items/Gems/SkillGemLeapSlam")
    );
    assert_eq!((gem.level, gem.quality, gem.count), (Some(21), Some(20), 1));
    assert!(gem.enabled && gem.enable_global1 && gem.enable_global2);
    assert_eq!(groups[1].gems[2].name_spec, "Vaal Haste");
    assert!(!groups[1].gems[2].enable_global1);
    let sniper = &groups[2].gems[1];
    assert_eq!(sniper.name_spec, "Sniper's Mark");

    assert_eq!(doc.items.len(), 3);
    assert!(doc.items[0].text.starts_with("Rarity: RARE\nGhoul Horn"));
    assert!(
        doc.items[0]
            .text
            .ends_with("{crafted}+13 to all Attributes")
    );
    assert_eq!(doc.items[0].mod_ranges.len(), 7);
    assert_eq!(doc.item_sets.len(), 1);
    let slots = &doc.item_sets[0].slots;
    assert_eq!((slots[0].name.as_str(), slots[0].item_id), ("Weapon 1", 4));
    assert!(slots.iter().any(|s| s.item_id == 0));

    let set = &doc.config_sets[0];
    assert_eq!(set.title.as_deref(), Some("Default"));
    assert!(set.inputs.iter().any(|i| matches!(
        i,
        ConfigInput::Text { name, value } if name == "bandit" && value == "Eramir"
    )));
    assert!(set.inputs.iter().any(|i| i.name() == "conditionFullLife"));
    Ok(())
}

#[test]
fn parses_poe2_and_legacy_layouts() -> TestResult {
    let doc = parse(POE2_LEGACY)?;
    assert_eq!(doc.game, Game::Poe2);
    assert_eq!(doc.meta.main_socket_group, 2);
    assert!(doc.meta.character_level_auto_mode);
    assert_eq!((doc.active_spec, doc.specs.len()), (2, 2));
    let spec = &doc.specs[0];
    assert_eq!(spec.nodes, [10, 20, 30]);
    assert_eq!(spec.mastery_effects, [(1, 2), (3, 4)]);
    assert_eq!(spec.class_internal_id, Some(5));
    assert_eq!(spec.ascendancy_internal_id.as_deref(), Some("Witch1"));
    assert_eq!(spec.weapon_sets.get(&1), Some(&vec![10, 20]));
    assert_eq!(spec.attribute_overrides[0].str_nodes, [1, 2]);
    assert_eq!(spec.attribute_overrides[0].dex_nodes, [] as [u32; 0]);
    assert_eq!(spec.attribute_overrides[0].int_nodes, [3]);
    assert_eq!(doc.specs[1].nodes, Vec::<u32>::new());

    assert_eq!(doc.skill_sets.len(), 1);
    assert_eq!(doc.skill_sets[0].id, 1);
    assert_eq!(doc.skill_sets[0].groups[0].main_active_skill, 2);
    assert_eq!(doc.items[0].variant, Some(2));
    assert_eq!(doc.items[0].variant_alt, Some(3));
    assert_eq!(doc.items[0].text, "Rarity: RARE\n      Doom Crown");
    assert_eq!(doc.items[0].mod_ranges[0].range, 0.25);
    assert!(doc.item_sets[0].slots[0].active);
    assert_eq!(doc.config_sets.len(), 1);
    assert!(matches!(
        &doc.config_sets[0].placeholders[0],
        ConfigInput::Number { value, .. } if (*value - 84.5).abs() < f64::EPSILON
    ));
    assert!(matches!(
        &doc.config_sets[0].inputs[1],
        ConfigInput::Bool { value: false, .. }
    ));
    assert_eq!(doc.notes.as_deref(), Some("Line & text"));
    Ok(())
}

#[test]
fn serde_round_trips_the_document() -> TestResult {
    for xml in [POE1_SMOKE, POE2_LEGACY] {
        let doc = parse(xml)?;
        let json = serde_json::to_string(&doc)?;
        let back: BuildDocument = serde_json::from_str(&json)?;
        assert_eq!(back, doc);
    }
    Ok(())
}

#[test]
fn share_code_round_trips_through_the_parser() -> TestResult {
    let code = encode_share_code(POE1_SMOKE)?;
    assert_eq!(decode_share_code(&code)?, POE1_SMOKE);
    assert_eq!(parse(&decode_share_code(&code)?)?, parse(POE1_SMOKE)?);
    Ok(())
}

#[test]
fn reports_structural_errors() {
    assert!(matches!(
        BuildDocument::parse("<Other/>"),
        Err(BuildXmlError::UnexpectedRoot(tag)) if tag == "Other"
    ));
    assert!(matches!(
        BuildDocument::parse("<PathOfBuilding/>"),
        Err(BuildXmlError::MissingElement("Build"))
    ));
    assert!(matches!(
        BuildDocument::parse("<PathOfBuilding><Build"),
        Err(BuildXmlError::Xml(_))
    ));
    assert!(matches!(
        BuildDocument::parse(r#"<PathOfBuilding><Build level="x"/></PathOfBuilding>"#),
        Err(BuildXmlError::InvalidValue {
            attribute: "level",
            ..
        })
    ));
    assert!(matches!(
        BuildDocument::parse(
            r#"<PathOfBuilding><Build/><Config><Input number="1"/></Config></PathOfBuilding>"#
        ),
        Err(BuildXmlError::MissingAttribute { .. })
    ));
}

#[test]
fn rejects_non_finite_floats() {
    for value in ["NaN", "inf", "-inf", "infinity"] {
        let config = format!(
            r#"<PathOfBuilding><Build/><Config><Input name="a" number="{value}"/></Config></PathOfBuilding>"#
        );
        assert!(matches!(
            BuildDocument::parse(&config),
            Err(BuildXmlError::InvalidValue {
                attribute: "number",
                ..
            })
        ));
        let range = format!(
            r#"<PathOfBuilding><Build/><Items><Item id="1">x<ModRange id="1" range="{value}"/></Item></Items></PathOfBuilding>"#
        );
        assert!(matches!(
            BuildDocument::parse(&range),
            Err(BuildXmlError::InvalidValue {
                attribute: "range",
                ..
            })
        ));
    }
}

#[test]
fn clamps_poe2_level_only() -> TestResult {
    let level = |root: &str, level: &str| -> Result<u32, BuildXmlError> {
        let xml = format!(r#"<{root}><Build level="{level}"/></{root}>"#);
        Ok(parse(&xml)?.meta.level)
    };
    assert_eq!(level("PathOfBuilding2", "250")?, 100);
    assert_eq!(level("PathOfBuilding2", "0")?, 1);
    assert_eq!(level("PathOfBuilding2", "42")?, 42);
    assert_eq!(level("PathOfBuilding", "250")?, 250);
    Ok(())
}

/// Names of the inputs and placeholders that survive parsing `<Config>` content.
fn config_names(content: &str) -> Result<(Vec<String>, Vec<String>), BuildXmlError> {
    let xml = format!("<PathOfBuilding><Build/><Config>{content}</Config></PathOfBuilding>");
    let doc = parse(&xml)?;
    let set = &doc.config_sets[0];
    let names = |list: &[ConfigInput]| list.iter().map(|i| i.name().to_owned()).collect();
    Ok((names(&set.inputs), names(&set.placeholders)))
}

#[test]
fn ignores_inputs_without_a_value() -> TestResult {
    let (inputs, placeholders) = config_names(
        r#"<Input name="a"/><Placeholder name="b"/><Input name="c" boolean="true"/>"#,
    )?;
    assert_eq!((inputs, placeholders), (vec!["c".to_owned()], vec![]));
    Ok(())
}

#[test]
fn ignores_non_numeric_number_attributes() -> TestResult {
    // Upstream `tonumber("nil")` gives nil, so the input is ignored and the build still loads.
    let (inputs, placeholders) = config_names(
        r#"<Input name="a" number="nil"/><Placeholder name="b" number="abc" string="x"/>
        <Input name="c" number="2.5"/><Placeholder name="d" boolean="true"/>
        <Placeholder name="e" number="3"/>"#,
    )?;
    assert_eq!(inputs, ["c"]);
    // `<Placeholder>` ignores `boolean`, as upstream.
    assert_eq!(placeholders, ["e"]);
    Ok(())
}

#[test]
fn rejects_xml_node_bombs() {
    let xml = format!(
        "<PathOfBuilding><Build/><Notes>{}</Notes></PathOfBuilding>",
        "<a/>".repeat(1_100_000)
    );
    assert!(matches!(
        BuildDocument::parse(&xml),
        Err(BuildXmlError::Xml(_))
    ));
}

#[test]
fn treats_lua_nil_optional_attributes_as_absent() -> TestResult {
    let xml = r#"<PathOfBuilding2>
        <Build level="90"/>
        <Tree activeSpec="1">
            <Spec classId="1" ascendClassId="0" secondaryAscendClassId="nil"/>
        </Tree>
        <Skills activeSkillSet="1">
            <SkillSet id="1">
                <Skill enabled="true" mainActiveSkill="nil" mainActiveSkillCalcs="nil">
                    <Gem nameSpec="Spark" level="20" quality="0" count="nil"/>
                </Skill>
            </SkillSet>
        </Skills>
    </PathOfBuilding2>"#;
    let doc = parse(xml)?;
    assert_eq!(doc.specs[0].secondary_ascend_class_id, 0);
    let group = &doc.skill_sets[0].groups[0];
    assert_eq!(group.main_active_skill, 1);
    assert_eq!(group.gems[0].count, 1);
    Ok(())
}

#[test]
fn parses_stat_set_indexes_and_tree_versions() -> TestResult {
    let xml = r#"<PathOfBuilding2>
        <Build level="90"/>
        <Tree activeSpec="1">
            <Spec title="v03" treeVersion="0_3" classId="1" ascendClassId="0"/>
            <Spec title="v04" treeVersion="0_4" classId="1" ascendClassId="0"/>
            <Spec title="v05" treeVersion="0_5" classId="1" ascendClassId="0"/>
            <Spec title="v328" treeVersion="3_28" classId="1" ascendClassId="0"/>
            <Spec title="v329" treeVersion="3_29" classId="1" ascendClassId="0"/>
            <Spec title="v330" treeVersion="3_30" classId="1" ascendClassId="0"/>
            <Spec title="missing" classId="1" ascendClassId="0"/>
        </Tree>
        <Skills activeSkillSet="1">
            <SkillSet id="1">
                <Skill enabled="true" mainActiveSkill="1">
                    <Gem nameSpec="Detonating Arrow" skillId="DetonatingArrowPlayer"
                        statSetIndex="nil" statSetIndexCalcs="nil">
                        <StatSetIndex grantedEffect="DetonatingArrowPlayer" index="1"/>
                        <StatSetIndex grantedEffect="SpearfieldPlayer" index="2"/>
                        <StatSetIndex grantedEffect="IgnoredNil" index="nil"/>
                        <StatSetIndex index="4"/>
                        <StatSetCalcsIndex grantedEffect="DetonatingArrowPlayer" index="1"/>
                    </Gem>
                    <Gem nameSpec="Spark" skillId="SparkPlayer"/>
                </Skill>
            </SkillSet>
        </Skills>
    </PathOfBuilding2>"#;
    let doc = parse(xml)?;
    let versions: Vec<Option<&str>> = doc
        .specs
        .iter()
        .map(|s| s.tree_version.as_deref())
        .collect();
    assert_eq!(
        versions,
        [
            Some("0_3"),
            Some("0_4"),
            Some("0_5"),
            Some("3_28"),
            Some("3_29"),
            Some("3_30"),
            None,
        ]
    );
    let gems = &doc.skill_sets[0].groups[0].gems;
    assert_eq!(
        gems[0].stat_set_indexes.get("DetonatingArrowPlayer"),
        Some(&1)
    );
    assert_eq!(gems[0].stat_set_indexes.get("SpearfieldPlayer"), Some(&2));
    assert_eq!(gems[0].stat_set_indexes.len(), 2);
    assert!(gems[1].stat_set_indexes.is_empty());

    let json = serde_json::to_string(&doc)?;
    let round_tripped: BuildDocument = serde_json::from_str(&json)?;
    assert_eq!(round_tripped, doc);
    Ok(())
}

#[test]
fn rejects_invalid_stat_set_index() {
    let xml = r#"<PathOfBuilding2>
        <Build level="90"/>
        <Skills activeSkillSet="1">
            <SkillSet id="1">
                <Skill enabled="true">
                    <Gem nameSpec="Spark" skillId="SparkPlayer">
                        <StatSetIndex grantedEffect="SparkPlayer" index="abc"/>
                    </Gem>
                </Skill>
            </SkillSet>
        </Skills>
    </PathOfBuilding2>"#;
    assert!(matches!(
        parse(xml),
        Err(BuildXmlError::InvalidValue {
            attribute: "index",
            ..
        })
    ));
}

fn custom_mods_set(content: &str) -> Result<pob_core::build_xml::ConfigSet, BuildXmlError> {
    let xml = format!(
        "<PathOfBuilding><Build/><Config><ConfigSet id=\"1\">{content}</ConfigSet></Config>\
         </PathOfBuilding>"
    );
    Ok(parse(&xml)?.config_sets.remove(0))
}

#[test]
fn parses_custom_modifier_blocks_with_upstream_defaults() -> TestResult {
    let set = custom_mods_set(
        r#"<CustomModifierBlock title="Rings" enabled="false">+1 to A</CustomModifierBlock>
        <CustomModifierBlock enabled="nil">+2 to B</CustomModifierBlock>
        <CustomModifierBlock/>"#,
    )?;
    let blocks: Vec<_> = set
        .custom_modifier_blocks
        .iter()
        .map(|b| (b.title.as_str(), b.enabled, b.text.as_str()))
        .collect();
    assert_eq!(
        blocks,
        [
            ("Rings", false, "+1 to A"),
            ("Default", false, "+2 to B"),
            ("Default", true, ""),
        ]
    );
    Ok(())
}

#[test]
fn legacy_config_keeps_custom_modifier_blocks_in_set_one() -> TestResult {
    let xml = r"<PathOfBuilding><Build/><Config>
        <CustomModifierBlock>+1 to A</CustomModifierBlock></Config></PathOfBuilding>";
    let doc = parse(xml)?;
    assert_eq!(doc.config_sets[0].id, 1);
    assert_eq!(doc.config_sets[0].custom_modifier_blocks.len(), 1);
    Ok(())
}

#[test]
fn effective_custom_mods_joins_enabled_blocks() -> TestResult {
    let set = custom_mods_set(
        r#"<Input name="customMods" string="legacy"/>
        <CustomModifierBlock title="a" enabled="true">+1 to A</CustomModifierBlock>
        <CustomModifierBlock title="b" enabled="false">+2 to B</CustomModifierBlock>
        <CustomModifierBlock title="c">+3 to C</CustomModifierBlock>"#,
    )?;
    assert_eq!(
        set.effective_custom_mods().as_deref(),
        Some("+1 to A\n+3 to C")
    );
    Ok(())
}

#[test]
fn effective_custom_mods_uses_legacy_input_only_without_blocks() -> TestResult {
    let set = custom_mods_set(r#"<Input name="customMods" string="legacy"/>"#)?;
    assert_eq!(set.effective_custom_mods().as_deref(), Some("legacy"));
    assert_eq!(custom_mods_set("")?.effective_custom_mods(), None);
    Ok(())
}

#[test]
fn effective_custom_mods_ignores_legacy_input_when_blocks_exist() -> TestResult {
    let legacy = r#"<Input name="customMods" string="legacy"/>"#;
    for blocks in [
        r#"<CustomModifierBlock enabled="false">+2 to B</CustomModifierBlock>"#,
        r#"<CustomModifierBlock enabled="true"></CustomModifierBlock><CustomModifierBlock enabled="true"></CustomModifierBlock>"#,
    ] {
        let set = custom_mods_set(&format!("{legacy}{blocks}"))?;
        assert_eq!(set.effective_custom_mods().as_deref(), Some(""));
    }
    Ok(())
}

#[test]
fn effective_custom_mods_falls_back_to_legacy_for_single_empty_block() -> TestResult {
    let legacy = r#"<Input name="customMods" string="legacy"/>"#;
    for block in [
        r#"<CustomModifierBlock enabled="true"></CustomModifierBlock>"#,
        r#"<CustomModifierBlock enabled="false"></CustomModifierBlock>"#,
    ] {
        let set = custom_mods_set(&format!("{legacy}{block}"))?;
        assert_eq!(set.effective_custom_mods().as_deref(), Some("legacy"));

        let without_legacy = custom_mods_set(block)?;
        assert_eq!(without_legacy.effective_custom_mods().as_deref(), Some(""));
    }
    Ok(())
}

#[test]
fn effective_custom_mods_skips_empty_enabled_blocks() -> TestResult {
    let set = custom_mods_set(
        r"<CustomModifierBlock>+1 to A</CustomModifierBlock>
        <CustomModifierBlock></CustomModifierBlock>
        <CustomModifierBlock>+3 to C</CustomModifierBlock>",
    )?;
    assert_eq!(
        set.effective_custom_mods().as_deref(),
        Some("+1 to A\n+3 to C")
    );
    Ok(())
}
