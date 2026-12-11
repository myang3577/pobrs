//! Parser tests for the magnitude of damaging and elemental ailments.

use pob_core::mod_db::{KeywordFlags, ModValue};

use crate::{parse_ok, single};

#[test]
fn damaging_ailment_magnitude_needs_a_damaging_ailment() {
    let keywords = KeywordFlags::POISON | KeywordFlags::BLEED | KeywordFlags::IGNITE;
    for line in [
        "20% increased Magnitude of Damaging Ailments",
        "20% increased Magnitude of Damaging Ailments you inflict",
    ] {
        let modifier = single(line);
        assert_eq!(modifier.name, "AilmentMagnitude");
        assert_eq!(modifier.keyword_flags, keywords);
    }
}

#[test]
fn minion_damaging_ailment_magnitude_is_a_minion_modifier() {
    let modifier = single("Minions have 21% increased Magnitude of Damaging Ailments");
    assert_eq!(modifier.name, "MinionModifier");
}

#[test]
fn elemental_ailment_magnitude_scales_ignite_shock_and_chill() {
    let names = [
        "AilmentMagnitude",
        "EnemyShockMagnitude",
        "EnemyChillMagnitude",
    ];
    let any = parse_ok("21% increased Magnitude of Elemental Ailments you inflict");
    let spell = parse_ok("21% reduced Magnitude of Elemental Ailments you inflict with Spells");
    for (mods, value) in [(&any, 21.0), (&spell, -21.0)] {
        let found: Vec<_> = mods.iter().map(|m| m.name.as_str()).collect();
        assert_eq!(found, names);
        assert!(mods.iter().all(|m| m.value == ModValue::Number(value)));
    }
    assert_eq!(any[0].keyword_flags, KeywordFlags::IGNITE);
    assert_eq!(any[1].keyword_flags, KeywordFlags::NONE);
    assert_eq!(
        spell[0].keyword_flags,
        KeywordFlags::IGNITE | KeywordFlags::SPELL | KeywordFlags::MATCH_ALL
    );
    assert_eq!(spell[1].keyword_flags, KeywordFlags::SPELL);
}
