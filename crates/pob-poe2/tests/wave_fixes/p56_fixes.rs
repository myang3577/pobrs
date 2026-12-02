//! Regression tests for the p4-56 `PoE` 2 parity fixes: attribute requirement gem levels and the
//! totem wordings.

use pob_core::mod_db::{KeywordFlags, ModTag, ModType, ModValue};
use pob_poe2::mod_parser::parse_mod;

/// Parses a line that must be read completely into one mod.
fn one_mod(line: &str) -> pob_core::mod_db::Mod {
    let result = parse_mod(line);
    assert_eq!(result.unparsed_remainder, None, "line: {line}");
    assert_eq!(result.mods.len(), 1, "line: {line}");
    result.mods[0].clone()
}

#[test]
fn p56_gem_level_with_attribute_requirement_matches_a_pseudo_skill_type() {
    for (line, attribute) in [
        (
            "+2 to Level of all Skills with a Dexterity requirement",
            "GemRequiresDexterity",
        ),
        (
            "+2 to Level of all Skills with a Strength requirement",
            "GemRequiresStrength",
        ),
        (
            "+2 to Level of all Skills with an Intelligence requirement",
            "GemRequiresIntelligence",
        ),
    ] {
        let m = one_mod(line);
        assert_eq!(
            (m.name.as_str(), m.mod_type),
            ("GemLevel", ModType::Base),
            "{line}"
        );
        assert_eq!(m.value, ModValue::Number(2.0), "{line}");
        assert_eq!(m.tags.len(), 1, "{line}");
        assert!(
            matches!(m.tags[0], ModTag::SkillType { neg: false, .. }),
            "{line}: {attribute}"
        );
    }
}

#[test]
fn p56_totem_wordings_read_stats_and_per_totem_tags() {
    let cases = [
        (
            "30% increased Totem Placement speed",
            "TotemPlacementSpeed",
            ModType::Inc,
            30.0,
        ),
        ("16% increased Totem Life", "TotemLife", ModType::Inc, 16.0),
        (
            "30% increased Totem Duration",
            "TotemDuration",
            ModType::Inc,
            30.0,
        ),
        (
            "+1 to maximum number of Summoned Totems",
            "ActiveTotemLimit",
            ModType::Base,
            1.0,
        ),
        (
            "Totems gain +20% to all Elemental Resistances",
            "TotemElementalResist",
            ModType::Base,
            20.0,
        ),
        (
            "Totems gain +2% to all Maximum Elemental Resistances",
            "TotemElementalResistMax",
            ModType::Base,
            2.0,
        ),
        (
            "Totems gain +12% to Fire Resistance",
            "TotemFireResist",
            ModType::Base,
            12.0,
        ),
    ];
    for (line, name, mod_type, value) in cases {
        let m = one_mod(line);
        assert_eq!((m.name.as_str(), m.mod_type), (name, mod_type), "{line}");
        assert_eq!(m.value, ModValue::Number(value), "{line}");
    }
    let damage = one_mod("20% increased Totem Damage");
    assert_eq!(damage.name, "Damage");
    assert_eq!(damage.keyword_flags, KeywordFlags::TOTEM);
    for line in [
        "Spells Cast by Totems have 3% increased Cast Speed per Summoned Totem",
        "10% increased Attack Damage per Summoned Totem in your Presence",
    ] {
        let m = one_mod(line);
        assert!(
            m.tags
                .iter()
                .any(|t| matches!(t, ModTag::PerStat(p) if p.stat == "TotemsSummoned")),
            "{line}"
        );
    }
}
