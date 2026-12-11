//! Wordings of meta gem Energy and dodge rolls.

use pob_core::mod_db::ModType;
use pob_poe2::mod_parser::parse_mod;

fn parsed(line: &str) -> Vec<(String, ModType, Option<f64>, usize)> {
    let result = parse_mod(line);
    assert_eq!(result.unparsed_remainder, None, "{line}");
    result
        .mods
        .into_iter()
        .map(|m| (m.name, m.mod_type, m.value.as_number(), m.tags.len()))
        .collect()
}

#[test]
fn energy_wordings_name_the_skill_type() {
    for (line, name, mod_type, value, tags) in [
        (
            "Meta Skills gain 20% increased Energy",
            "EnergyGenerated",
            ModType::Inc,
            20.0,
            1,
        ),
        (
            "Meta Skills gain 20% reduced Energy",
            "EnergyGenerated",
            ModType::Inc,
            -20.0,
            1,
        ),
        (
            "Meta Skills gain 35% more Energy",
            "EnergyGenerated",
            ModType::More,
            35.0,
            1,
        ),
        (
            "Meta Skills gain 10% increased Energy while on Full Mana",
            "EnergyGenerated",
            ModType::Inc,
            10.0,
            2,
        ),
        (
            "35% chance for Trigger skills to refund half of Energy Spent",
            "EnergyRefundChance",
            ModType::Base,
            35.0,
            1,
        ),
        (
            "Invocated skills have 40% increased Maximum Energy",
            "MaximumEnergy",
            ModType::Inc,
            40.0,
            1,
        ),
        (
            "Invocated Spells have 15% chance to consume half as much Energy",
            "EnergyConsumeHalfChance",
            ModType::Base,
            15.0,
            1,
        ),
        (
            "10% faster Dodge Roll",
            "DodgeRollSpeed",
            ModType::Inc,
            10.0,
            0,
        ),
        (
            "+1 metre to Dodge Roll distance",
            "DodgeRollDistance",
            ModType::Base,
            1.0,
            0,
        ),
        (
            "Your Totem Limit is doubled",
            "ActiveTotemLimit",
            ModType::More,
            100.0,
            0,
        ),
    ] {
        let expected = vec![(name.to_owned(), mod_type, Some(value), tags)];
        assert_eq!(parsed(line), expected, "{line}");
    }
}

#[test]
fn trigger_lines_of_granted_skills_add_no_modifier() {
    for line in [
        "Trigger Elemental Storm on Critical Hit with Spells",
        "Trigger Elemental Expression on Melee Critical Hit",
        "Trigger Spark Skill on killing a Shocked Enemy",
        "Trigger Decompose every 1.5 metres travelled",
    ] {
        assert!(parsed(line).is_empty(), "{line}");
    }
}
