//! Regression tests for the review fixes of wave 26 (`rev-phase4-wave26`).

use pob_core::mod_db::{ModTag, ModType};
use pob_poe2::mod_parser::parse_mod;

fn has_close_range(tags: &[ModTag]) -> bool {
    tags.iter()
        .any(|tag| matches!(tag, ModTag::Condition { var, .. } if var == "AtCloseRange"))
}

#[test]
fn p98_close_range_accuracy_is_accuracy_vs_enemy() {
    for (line, mod_type, value) in [
        (
            "16% increased Accuracy Rating at Close Range",
            ModType::Inc,
            16.0,
        ),
        (
            "10% more Accuracy Rating at Close Range",
            ModType::More,
            10.0,
        ),
    ] {
        let result = parse_mod(line);
        assert!(result.is_complete(), "{line}");
        let parsed = &result.mods[0];
        assert_eq!(parsed.name, "AccuracyVsEnemy", "{line}");
        assert_eq!(parsed.mod_type, mod_type, "{line}");
        assert_eq!(parsed.value.as_number(), Some(value), "{line}");
        assert!(has_close_range(&parsed.tags), "{line}");
    }
}

#[test]
fn p98_gain_as_extra_random_element() {
    let plain = parse_mod("Gain 8% of Damage as Extra Damage of a random Element");
    assert!(plain.is_complete());
    assert_eq!(plain.mods[0].name, "DamageGainAsRandom");
    assert_eq!(plain.mods[0].value.as_number(), Some(8.0));
    assert_eq!(plain.mods[0].tags.len(), 0);

    let form =
        parse_mod("Gain 8% of Damage as Extra Damage of a random Element while Shapeshifted");
    assert!(form.is_complete());
    assert_eq!(form.mods[0].name, "DamageGainAsRandom");
    assert!(
        form.mods[0]
            .tags
            .iter()
            .any(|tag| matches!(tag, ModTag::Condition { var, .. } if var == "Shapeshifted"))
    );
    // Upstream has no random destination for a typed source.
    assert!(!parse_mod("Gain 8% of Fire Damage as Extra Damage of a random Element").is_complete());
}
