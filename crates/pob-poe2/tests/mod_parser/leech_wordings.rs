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

#[test]
fn leech_rate_and_amount_wordings_name_the_leech_stats() {
    let amount = parse_mod("12% increased amount of Life Leeched");
    assert_eq!(amount.unparsed_remainder, None);
    assert_eq!(amount.mods[0].name, "MaxLifeLeechRate");
    assert_eq!(amount.mods[0].mod_type, ModType::Inc);
    assert_eq!(amount.mods[0].value, ModValue::Number(12.0));
    let rate = parse_mod("15% increased total recovery per second from Life Leech");
    assert_eq!(rate.unparsed_remainder, None);
    assert_eq!(rate.mods[0].name, "LifeLeechRate");
    let instance = parse_mod("20% increased Maximum Recovery per Mana Leech");
    assert_eq!(instance.unparsed_remainder, None);
    assert_eq!(instance.mods[0].name, "MaxManaLeechInstance");
}

#[test]
fn leech_life_speed_scales_the_leech_rate() {
    let faster = parse_mod("Leech Life 15% faster");
    assert_eq!(faster.unparsed_remainder, None);
    assert_eq!(faster.mods[0].name, "LifeLeechRate");
    assert_eq!(faster.mods[0].value, ModValue::Number(15.0));
    let slower = parse_mod("Leech Life 10% slower");
    assert_eq!(slower.mods[0].value, ModValue::Number(-10.0));
}
