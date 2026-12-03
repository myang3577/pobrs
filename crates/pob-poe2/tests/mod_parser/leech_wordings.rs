//! Parser tests for instant leech wordings.

use pob_core::mod_db::{ModType, ModValue};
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
