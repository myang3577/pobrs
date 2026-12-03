//! Parser tests for the reservation, recent-hit, and skill-keyword speed lines of the p4-68 wave.

use pob_core::mod_db::{KeywordFlags, Mod, ModTag, ModType};
use pob_poe2::mod_parser::parse_mod;

fn parse_one(line: &str) -> Mod {
    let result = parse_mod(line);
    assert_eq!(result.unparsed_remainder, None, "line: {line}");
    assert_eq!(result.mods.len(), 1, "line: {line}");
    result
        .mods
        .into_iter()
        .next()
        .unwrap_or_else(|| Mod::flag("unreachable"))
}

fn skill_type_neg(m: &Mod) -> Vec<bool> {
    m.tags
        .iter()
        .filter_map(|t| match t {
            ModTag::SkillType { neg, .. } => Some(*neg),
            _ => None,
        })
        .collect()
}

#[test]
fn totems_reserve_spirit_sets_ancestral_bond() {
    let result = parse_mod("Totems reserve 75 Spirit each");
    assert_eq!(result.unparsed_remainder, None);
    assert_eq!(result.mods.len(), 2, "{:?}", result.mods);
    let (bond, spirit) = (&result.mods[0], &result.mods[1]);
    assert_eq!(bond.name, "AncestralBond");
    assert_eq!(
        (spirit.name.as_str(), spirit.mod_type),
        ("ExtraSpirit", ModType::Base)
    );
    assert!(matches!(
        spirit.tags.as_slice(),
        [ModTag::SkillType { neg: false, .. }]
    ));
}

#[test]
fn group_reservation_efficiency_lines() {
    for (line, mod_type, value, neg) in [
        (
            "Meta Skills have 20% increased Reservation Efficiency",
            ModType::Inc,
            20.0,
            false,
        ),
        (
            "12% increased Reservation Efficiency of Minion Skills",
            ModType::Inc,
            12.0,
            false,
        ),
        (
            "8% increased Reservation Efficiency of Herald Skills",
            ModType::Inc,
            8.0,
            false,
        ),
        (
            "Non-Minion Skills have 50% less Reservation Efficiency",
            ModType::More,
            -50.0,
            true,
        ),
    ] {
        let m = parse_one(line);
        assert_eq!(m.name, "ReservationEfficiency", "{line}");
        assert_eq!(m.mod_type, mod_type, "{line}");
        assert_eq!(m.value.as_number(), Some(value), "{line}");
        assert_eq!(skill_type_neg(&m), vec![neg], "{line}");
    }
}

#[test]
fn persistent_buffs_less_reservation_has_two_skill_type_tags() {
    let m = parse_one("Persistent Buffs have 50% less Reservation");
    assert_eq!((m.name.as_str(), m.mod_type), ("Reserved", ModType::More));
    assert_eq!(m.value.as_number(), Some(-50.0));
    assert_eq!(skill_type_neg(&m), vec![false, false]);
}

#[test]
fn rage_effect_scales_every_rage_lines() {
    let m = parse_one("Every Rage also grants 1% increased Armour");
    assert_eq!((m.name.as_str(), m.mod_type), ("Armour", ModType::Inc));
    assert!(matches!(m.tags.as_slice(), [ModTag::Multiplier(t)] if t.var == "RageEffect"));
}

#[test]
fn recent_hit_and_surrounded_conditions() {
    for (line, var) in [
        (
            "20% increased Evasion Rating if you have Hit an Enemy Recently",
            "HitRecently",
        ),
        (
            "30% increased Evasion Rating if you've Hit an Enemy Recently",
            "HitRecently",
        ),
        (
            "25% increased Armour if you've Hit an Enemy with a Melee Attack Recently",
            "HitMeleeRecently",
        ),
        (
            "30% increased Evasion Rating while Surrounded",
            "Surrounded",
        ),
    ] {
        let m = parse_one(line);
        assert!(
            matches!(m.tags.as_slice(), [ModTag::Condition { var: v, neg: false }] if v == var),
            "{line}: {:?}",
            m.tags
        );
    }
}

#[test]
fn speed_with_element_skills_uses_keyword_flags() {
    let lightning = parse_one("3% increased Attack and Cast Speed with Lightning Skills");
    assert_eq!(lightning.name, "Speed");
    assert_eq!(lightning.keyword_flags, KeywordFlags::LIGHTNING);
    let elemental = parse_one("5% increased Attack and Cast Speed with Elemental Skills");
    let expected = KeywordFlags::from_bits(
        KeywordFlags::LIGHTNING.bits() | KeywordFlags::COLD.bits() | KeywordFlags::FIRE.bits(),
    );
    assert_eq!(elemental.keyword_flags, expected);
}
