//! Regression tests for the review fixes of wave 26 (`rev-phase4-wave26`).

use super::super::wave7_helpers::num;
use crate::common::eval_build;
use pob_core::mod_db::{ModTag, ModType};
use pob_poe2::mod_parser::parse_mod;
use serde_json::json;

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

#[test]
fn p98_banner_skills_aura_magnitudes() {
    let result = parse_mod("Banner Skills have 15% increased Aura Magnitudes");
    assert!(result.is_complete());
    assert_eq!(result.mods[0].name, "Magnitude");
    assert_eq!(result.mods[0].mod_type, ModType::Inc);
    assert_eq!(result.mods[0].value.as_number(), Some(15.0));
    assert!(matches!(
        result.mods[0].tags.as_slice(),
        [ModTag::SkillType { neg: false, .. }]
    ));
}

#[test]
fn p98_unknown_quest_inputs_have_no_effect() -> Result<(), String> {
    let life_inc = |name: &str| -> Result<f64, String> {
        let config = format!(r#"<Input name="{name}" string="25% increased maximum Life"/>"#);
        let out = eval_build(&json!([]), &json!([]), "", "", &config)?;
        num(&out, "Life")
    };
    let baseline = life_inc("unrelated")?;
    assert!(life_inc("questAct 3Venom CryptsVenom Draught")? > baseline);
    // The name format of older builds is not a quest option upstream.
    assert_eq!(life_inc("questAct3NormalThe Venom Crypts")?, baseline);
    Ok(())
}
