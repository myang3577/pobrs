//! Switchable passive nodes take the stats of the option for the build class, of the attribute
//! option, or of the variant that the spec chose.

use crate::{NO_QUESTS, build, num, run};

#[test]
fn switchable_node_uses_the_option_of_the_build_class() -> Result<(), String> {
    let plain = run(&build(1, "1", "", "", NO_QUESTS)?)?;
    let switched = run(&build(1, "1,13", "", "", NO_QUESTS)?)?;
    assert_eq!(num(&switched, "Spirit"), 30.0);
    assert_eq!(num(&switched, "Life"), num(&plain, "Life"));
    Ok(())
}

#[test]
fn switchable_node_uses_the_ascendancy_option_when_the_class_has_none() -> Result<(), String> {
    let mut doc = build(1, "1,13", "", "", NO_QUESTS)?;
    doc.meta.class_name = Some("Mercenary".to_owned());
    doc.meta.ascend_class_name = Some("Chronomancer".to_owned());
    assert_eq!(num(&run(&doc)?, "Spirit"), 45.0);
    // The class option wins over the ascendancy option.
    doc.meta.class_name = Some("Sorceress".to_owned());
    assert_eq!(num(&run(&doc)?, "Spirit"), 30.0);
    Ok(())
}

/// Body armour with 100 energy shield.
const ROBE: &str = "<Item id=\"1\">Rarity: NORMAL\nTest Robe</Item>\
                    <ItemSet id=\"1\"><Slot name=\"Body Armour\" itemId=\"1\"/></ItemSet>";

#[test]
fn traveller_s_wisdom_unlocks_the_other_attribute_options() -> Result<(), String> {
    let defences = r#"<AttributeOverride strNodes="" dexNodes="" intNodes="">
        <other id="3" dn="Defences"/></AttributeOverride>"#;
    let with = run(&build(1, "1,3,46454", defences, ROBE, NO_QUESTS)?)?;
    assert_eq!(num(&with, "EnergyShield"), 105.0);
    // Without Traveller's Wisdom the option has no effect, as upstream drops it.
    let without = run(&build(1, "1,3", defences, ROBE, NO_QUESTS)?)?;
    assert_eq!(num(&without, "EnergyShield"), 100.0);
    assert_eq!(num(&without, "Str"), 7.0);
    Ok(())
}

#[test]
fn a_variant_node_uses_the_chosen_variant() -> Result<(), String> {
    let spirit = |nodes: &str, overrides: &str| -> Result<f64, String> {
        Ok(num(
            &run(&build(1, nodes, overrides, "", NO_QUESTS)?)?,
            "Spirit",
        ))
    };
    let plain = spirit("1", "")?;
    let karui = r#"<VariantOverride nodeId="30" effectId="102"/>"#;
    assert_eq!(spirit("1,30", karui)?, 40.0);
    let vaal = r#"<VariantOverride nodeId="30" effectId="101"/>"#;
    assert_eq!(spirit("1,30", vaal)?, 20.0);
    // Without a chosen variant, the node has its own stats, which are none here.
    assert_eq!(spirit("1,30", "")?, plain);
    Ok(())
}

#[test]
fn a_node_counts_only_while_its_variant_is_chosen() -> Result<(), String> {
    let life = |nodes: &str, overrides: &str| -> Result<f64, String> {
        Ok(num(
            &run(&build(1, nodes, overrides, "", NO_QUESTS)?)?,
            "Life",
        ))
    };
    let plain = life("1,30", "")?;
    let karui = r#"<VariantOverride nodeId="30" effectId="102"/>"#;
    assert_eq!(life("1,30,31", karui)? - plain, 10.0);
    let vaal = r#"<VariantOverride nodeId="30" effectId="101"/>"#;
    assert_eq!(life("1,30,31", vaal)?, plain);
    // The variant node must be allocated too.
    assert_eq!(life("1,31", karui)?, life("1", "")?);
    // A preview node never counts.
    assert_eq!(life("1,30,32", "")?, plain);
    Ok(())
}

#[test]
fn traveller_s_wisdom_lines_are_supported_and_have_no_modifiers() {
    for line in [
        "Attribute Passive Skills can instead grant 5% increased Damage",
        "Attribute Passive Skills can instead grant 5% increased Defences",
        "Attribute Passive Skills can instead grant 5% increased Cost Efficiency",
    ] {
        let result = pob_poe2::mod_parser::parse_mod(line);
        assert!(result.is_complete(), "line: {line}");
        assert_eq!(result.mods, [], "line: {line}");
    }
}
