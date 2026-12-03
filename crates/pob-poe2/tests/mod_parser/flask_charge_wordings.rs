//! Parser tests for flask and charm charge wordings.

use pob_core::mod_db::ModType;
use pob_poe2::mod_parser::parse_mod;

fn name_and_type(line: &str) -> (String, ModType) {
    let result = parse_mod(line);
    assert_eq!(result.unparsed_remainder, None, "line: {line}");
    let first = result.mods.first();
    assert!(first.is_some(), "line: {line}");
    first.map_or((String::new(), ModType::Base), |m| {
        (m.name.clone(), m.mod_type)
    })
}

#[test]
fn charges_gained_scales_charge_gain_not_maximum_charges() {
    assert_eq!(
        name_and_type("50% increased Charges gained"),
        ("FlaskChargesGained".to_owned(), ModType::Inc)
    );
    assert_eq!(
        name_and_type("20% increased Charges"),
        ("FlaskCharges".to_owned(), ModType::Inc)
    );
}

#[test]
fn charges_used_wordings_map_to_charges_used() {
    assert_eq!(
        name_and_type("20% reduced Charges used").0,
        "FlaskChargesUsed"
    );
    assert_eq!(
        name_and_type("20% reduced Flask Charges used from Mana Flasks").0,
        "ManaFlaskChargesUsed"
    );
}

#[test]
fn life_recovered_scales_flask_recovery() {
    assert_eq!(
        name_and_type("95% increased Life Recovered"),
        ("FlaskRecovery".to_owned(), ModType::Inc)
    );
}
