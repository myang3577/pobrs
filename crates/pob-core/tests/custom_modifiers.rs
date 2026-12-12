//! Custom modifier blocks of the config sets (`<CustomModifierBlock>`, upstream `ConfigTab`).

use pob_core::build_xml::{BuildDocument, BuildXmlError};

type TestResult = Result<(), Box<dyn std::error::Error>>;

fn parse(xml: &str) -> Result<BuildDocument, BuildXmlError> {
    BuildDocument::parse(xml)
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
fn custom_mod_sources_name_each_block_as_upstream() -> TestResult {
    let set = custom_mods_set(
        r#"<CustomModifierBlock title="a" enabled="true">+1 to A</CustomModifierBlock>
        <CustomModifierBlock title="b" enabled="false">+2 to B</CustomModifierBlock>"#,
    )?;
    let named = |source: &str, text: &str| (source.to_owned(), text.to_owned());
    assert_eq!(set.custom_mod_sources(), [named("Custom:a", "+1 to A")]);
    let legacy = custom_mods_set(r#"<Input name="customMods" string="legacy"/>"#)?;
    assert_eq!(legacy.custom_mod_sources(), [named("Custom", "legacy")]);
    assert_eq!(custom_mods_set("")?.custom_mod_sources(), []);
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
