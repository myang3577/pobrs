//! Parser tests for leech wordings.

use pob_core::mod_db::{ModFlags, ModType, ModValue};
use pob_poe2::mod_parser::parse_mod;

#[test]
fn partial_instant_leech_sets_the_proportion_for_each_resource() {
    let result = parse_mod("8% of Leech is Instant");
    assert_eq!(result.unparsed_remainder, None);
    let mut names: Vec<&str> = result.mods.iter().map(|m| m.name.as_str()).collect();
    names.sort_unstable();
    assert_eq!(
        names,
        [
            "InstantEnergyShieldLeech",
            "InstantLifeLeech",
            "InstantManaLeech"
        ]
    );
    assert!(
        result
            .mods
            .iter()
            .all(|m| m.mod_type == ModType::Base && m.value == ModValue::Number(8.0))
    );
}

#[test]
fn full_instant_leech_stays_at_one_hundred() {
    let result = parse_mod("Life Leech is Instant");
    assert_eq!(result.mods.len(), 1);
    assert_eq!(result.mods[0].value, ModValue::Number(100.0));
}

#[test]
fn amount_wordings_name_the_leech_amount_stats() {
    for (resource, name) in [
        ("Life", "LifeLeechAmount"),
        ("Mana", "ManaLeechAmount"),
        ("Energy Shield", "EnergyShieldLeechAmount"),
    ] {
        let amount = parse_mod(&format!("12% increased amount of {resource} Leeched"));
        assert_eq!(amount.unparsed_remainder, None);
        assert_eq!(amount.mods[0].name, name);
        assert_eq!(amount.mods[0].mod_type, ModType::Inc);
        assert_eq!(amount.mods[0].value, ModValue::Number(12.0));
    }
}

#[test]
fn leech_speed_wordings_scale_the_leech_rate() {
    for (line, name, kind, value) in [
        ("Leech Life 15% faster", "LifeLeechRate", ModType::Inc, 15.0),
        (
            "Leech Mana 10% slower",
            "ManaLeechRate",
            ModType::Inc,
            -10.0,
        ),
        (
            "Leech Energy Shield 20% more quickly",
            "EnergyShieldLeechRate",
            ModType::More,
            20.0,
        ),
        (
            "Leech Life 5% less quickly",
            "LifeLeechRate",
            ModType::More,
            -5.0,
        ),
    ] {
        let mods = parse_mod(line).mods;
        let found: Vec<_> = mods
            .iter()
            .map(|m| (m.name.as_str(), m.mod_type, m.value.as_number()))
            .collect();
        assert_eq!(found, [(name, kind, Some(value))], "{line}");
    }
    assert_eq!(parse_mod("Leech 30% faster").mods.len(), 3);
}

#[test]
fn leeches_wording_applies_to_attacks_only() {
    let global = parse_mod("Leech 5% of Physical Damage as Life");
    assert!(global.mods[0].flags.is_empty());
    for line in [
        "Leeches 5% of Physical Damage as Life",
        "Leeches 5% of Physical Attack Damage as Life",
    ] {
        let local = parse_mod(line);
        assert_eq!(local.mods[0].name, "PhysicalDamageLifeLeech", "{line}");
        assert_eq!(local.mods[0].flags, ModFlags::ATTACK, "{line}");
    }
}

#[test]
fn leech_source_wording_can_name_every_resource() {
    let all = parse_mod("Leech recovers based on Chaos damage instead of Physical damage");
    assert_eq!(all.unparsed_remainder, None);
    for resource in ["Life", "Mana", "EnergyShield"] {
        for name in [
            format!("{resource}LeechBasedOnChaosDamage"),
            format!("Condition:No{resource}LeechFromPhysicalDamage"),
        ] {
            assert!(all.mods.iter().any(|m| m.name == name), "{name}");
        }
    }
}
