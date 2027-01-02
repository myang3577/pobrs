//! Chill and shock magnitude modifiers that need a critical hit change only the ailments that
//! critical hits inflict. The effect modifier is the average of the ailments.

use serde_json::{Value, json};

use crate::common::builders::{mod_json, num};
use crate::common::{eval_simple, gem_slot, skill_with_stat_map};

fn magnitude_skill(ailment: &str, element: &str, hits: bool) -> Value {
    let crit_condition = json!([{ "type": "Condition", "var": "CriticalStrike" }]);
    let map = json!({
        "ailment_magnitude": {
            "mods": [mod_json(
                &format!("Enemy{ailment}Magnitude"), "INC", &Value::Null, &crit_condition,
            )],
            "groups": [], "div": null, "mult": null, "value": null, "base": null,
            "skill_flag": null
        }
    });
    let types: &[&str] = if hits {
        &["Spell", "Damage"]
    } else {
        &["Spell", "ChillingArea"]
    };
    skill_with_stat_map(
        "AilmentNova",
        Some(1.0),
        types,
        &["spell"],
        &json!([
            { "key": format!("min_{element}"), "value": 1000.0 },
            { "key": format!("max_{element}"), "value": 1000.0 },
            { "key": "ailment_magnitude", "value": 20.0 }
        ]),
        &map,
    )
}

/// Effect modifier with `crit_chance` percent critical hits, for a skill with 20% increased
/// magnitude of critical hits.
fn effect_mod(
    ailment: &str,
    element: &str,
    hits: bool,
    (crit_chance, line): (u32, &str),
) -> Result<f64, String> {
    let config = format!(
        r#"<Input name="customMods" string="+{crit_chance}% to Critical Hit Chance&#10;{line}"/>"#
    );
    let skills = json!([magnitude_skill(ailment, element, hits)]);
    let out = eval_simple(&skills, &gem_slot("AilmentNova", false), &config)?;
    num(&out, &format!("{ailment}EffectMod"))
}

const AILMENTS: [(&str, &str); 2] = [("Chill", "cold"), ("Shock", "lightning")];

#[test]
fn magnitude_from_critical_hits_counts_for_the_share_of_their_ailments() -> Result<(), String> {
    for (ailment, element) in AILMENTS {
        let effect = |crit| effect_mod(ailment, element, true, (crit, ""));
        assert!((effect(0)? - 1.0).abs() < 1e-9, "{ailment}");
        assert!((effect(100)? - 1.2).abs() < 1e-9, "{ailment}");
        let half = effect(50)?;
        assert!(half > 1.0 && half < 1.2, "{ailment}: {half}");
    }
    Ok(())
}

#[test]
fn magnitude_from_critical_hits_is_ignored_when_ailments_never_come_from_them() -> Result<(), String>
{
    let never = "Ailments never count as being from Critical Hits";
    for (ailment, element) in AILMENTS {
        let effect = effect_mod(ailment, element, true, (100, never))?;
        assert!((effect - 1.0).abs() < 1e-9, "{ailment}: {effect}");
    }
    Ok(())
}

#[test]
fn magnitude_from_critical_hits_is_ignored_when_the_skill_does_not_hit() -> Result<(), String> {
    let effect = effect_mod("Chill", "cold", false, (100, ""))?;
    assert!((effect - 1.0).abs() < 1e-9);
    Ok(())
}
