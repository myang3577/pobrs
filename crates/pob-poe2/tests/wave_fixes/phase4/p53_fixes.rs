//! Regression tests for the p4-53 `PoE` 2 parity fixes: projectile wordings, ailment magnitude
//! phrases, and the recoup recovery of the hit simulation.

use pob_core::mod_db::{KeywordFlags, ModFlags, ModType, ModValue};
use pob_poe2::mod_parser::parse_mod;
use serde_json::json;

use super::super::wave7_helpers::num;
use crate::common::eval_build;

/// Parses a line that must be read completely into one mod. Returns its name, type, and value.
fn one_mod(line: &str) -> (String, ModType, ModValue, ModFlags, KeywordFlags) {
    let result = parse_mod(line);
    assert_eq!(result.unparsed_remainder, None, "line: {line}");
    assert_eq!(result.mods.len(), 1, "line: {line}");
    let m = &result.mods[0];
    (
        m.name.clone(),
        m.mod_type,
        m.value.clone(),
        m.flags,
        m.keyword_flags,
    )
}

#[test]
fn p53_projectile_wordings_use_upstream_flags() {
    let cases = [
        (
            "Skills fire an additional Projectile",
            "ProjectileCount",
            1.0,
            ModFlags::NONE,
            KeywordFlags::NONE,
        ),
        (
            "Bow Attacks fire an additional Arrow",
            "ProjectileCount",
            1.0,
            ModFlags::NONE,
            KeywordFlags::ARROW,
        ),
        (
            "+24% Surpassing chance to fire an additional Arrow",
            "SurpassingProjectileChance",
            24.0,
            ModFlags::NONE,
            KeywordFlags::ARROW,
        ),
        (
            "25% chance for Spell Skills to fire 2 additional Projectiles",
            "TwoAdditionalProjectilesChance",
            25.0,
            ModFlags::SPELL,
            KeywordFlags::NONE,
        ),
        (
            "15% chance to Pierce an Enemy",
            "PierceChance",
            15.0,
            ModFlags::NONE,
            KeywordFlags::NONE,
        ),
        (
            "60% chance for Lightning Skills to Chain an additional time",
            "ChainChance",
            60.0,
            ModFlags::NONE,
            KeywordFlags::LIGHTNING,
        ),
    ];
    for (line, name, value, flags, keywords) in cases {
        assert_eq!(
            one_mod(line),
            (
                name.to_owned(),
                ModType::Base,
                ModValue::Number(value),
                flags,
                keywords
            ),
            "line: {line}"
        );
    }
}

#[test]
fn p53_ailment_magnitude_phrases_name_the_enemy_stats() {
    let (name, mod_type, value, ..) = one_mod("13% increased Magnitude of Shock you inflict");
    assert_eq!(
        (name.as_str(), mod_type, value),
        ("EnemyShockMagnitude", ModType::Inc, ModValue::Number(13.0))
    );
    let (name, mod_type, value, ..) = one_mod("25% less Magnitude of Shock you inflict");
    assert_eq!(
        (name.as_str(), mod_type, value),
        (
            "EnemyShockMagnitude",
            ModType::More,
            ModValue::Number(-25.0)
        )
    );
    let result = parse_mod("30% increased Magnitude of Non-Damaging Ailments you inflict");
    assert_eq!(result.unparsed_remainder, None);
    let names: Vec<&str> = result.mods.iter().map(|m| m.name.as_str()).collect();
    assert_eq!(
        names,
        [
            "EnemyShockMagnitude",
            "EnemyChillMagnitude",
            "EnemyFreezeBuildup"
        ]
    );
}

#[test]
fn p53_recoup_recovery_follows_the_damage_taken_in_the_hit_simulation() -> Result<(), String> {
    let cfg = r#"<CustomModifierBlock title="T" enabled="true">10% of Damage taken Recouped as Life</CustomModifierBlock>"#;
    let out = eval_build(&json!([]), &json!([]), "", "", cfg)?;
    let taken: f64 = ["Physical", "Lightning", "Cold", "Fire", "Chaos"]
        .iter()
        .map(|kind| num(&out, &format!("{kind}RecoupableDamageTaken")))
        .sum::<Result<f64, String>>()?;
    assert!(taken > 0.0);
    let recovered = num(&out, "TotalLifeRecoupRecovery")?;
    assert!((recovered - num(&out, "LifeRecoup")? / 100.0 * taken).abs() < 1e-6);
    // The recovery time is 8 seconds, and the average one adds the survival time.
    assert!((num(&out, "LifeRecoupRecoveryMax")? - recovered / 8.0).abs() < 1e-6);
    let wait = num(&out, "EHPSurvivalTime")? + 8.0;
    assert!((num(&out, "LifeRecoupRecoveryAvg")? - recovered / wait).abs() < 1e-6);
    assert_eq!(
        num(&out, "netLifeRecoupAndLossLostOverTimeMax")?,
        num(&out, "LifeRecoupRecoveryMax")?
    );
    Ok(())
}
