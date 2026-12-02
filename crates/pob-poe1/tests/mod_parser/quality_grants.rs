//! Lines that grant a stat per amount of item quality.

use pob_core::mod_db::ModTag;
use pob_core::mod_db::ModType::Base;

use crate::support::assert_mod;

#[test]
fn attribute_grants_per_quality_scale_with_item_quality() {
    for (stat, name) in [
        ("Strength", "Str"),
        ("Dexterity", "Dex"),
        ("Intelligence", "Int"),
        ("maximum Life", "Life"),
        ("maximum Mana", "Mana"),
    ] {
        let line = format!("Grants +1 to {stat} per 2% Quality");
        let m = assert_mod(&line, name, Base, 1.0);
        assert!(m.tags.iter().any(|t| matches!(
            t,
            ModTag::Multiplier(tag) if tag.var == "QualityOn{SlotName}" && tag.div == Some(2.0)
        )));
    }
}

#[test]
fn resistance_grants_per_quality_scale_with_item_quality() {
    assert_mod(
        "Grants +2% to Fire Resistance per 4% Quality",
        "FireResist",
        Base,
        2.0,
    );
}
