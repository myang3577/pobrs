//! Parser tests for warcry, life condition, and enemy distance wordings. The expected modifiers
//! are the `ModCache.lua` entries of the same lines.

use pob_core::mod_db::{KeywordFlags, ModTag, ModType, ModValue, MultiplierThresholdTag};

use crate::single;

/// The 32-bit FNV-1a id that the calculation uses for a skill type name.
fn skill_type_id(name: &str) -> u32 {
    name.bytes().fold(0x811c_9dc5, |hash: u32, byte| {
        (hash ^ u32::from(byte)).wrapping_mul(0x0100_0193)
    })
}

#[test]
fn ignore_warcry_cooldowns_overrides_the_cooldown_of_warcries() {
    let m = single("Ignore Warcry Cooldowns");
    assert_eq!(
        (m.name.as_str(), m.mod_type, &m.value),
        (
            "CooldownRecovery",
            ModType::Override,
            &ModValue::Number(0.0)
        )
    );
    assert_eq!(
        m.tags,
        [ModTag::SkillType {
            skill_type: skill_type_id("Warcry"),
            neg: false
        }]
    );
}

#[test]
fn warcry_cooldown_recovery_rate_has_the_warcry_keyword() {
    let m = single("15% increased Warcry Cooldown Recovery Rate");
    assert_eq!(
        (m.name.as_str(), m.mod_type, &m.value),
        ("CooldownRecovery", ModType::Inc, &ModValue::Number(15.0))
    );
    assert_eq!(m.keyword_flags, KeywordFlags::WARCRY);
}

#[test]
fn damage_with_warcries_has_the_warcry_keyword() {
    let m = single("15% increased Damage with Warcries");
    assert_eq!(
        (m.name.as_str(), m.mod_type, &m.value),
        ("Damage", ModType::Inc, &ModValue::Number(15.0))
    );
    assert_eq!(m.keyword_flags, KeywordFlags::WARCRY);
}

#[test]
fn when_not_on_full_life_needs_the_full_life_condition_to_be_false() {
    let m = single("20% faster start of Energy Shield Recharge when not on Full Life");
    assert_eq!(
        (m.name.as_str(), m.mod_type, &m.value),
        (
            "EnergyShieldRechargeFaster",
            ModType::Inc,
            &ModValue::Number(20.0)
        )
    );
    assert_eq!(m.tags, [ModTag::not_condition("FullLife")]);
}

#[test]
fn enemies_within_metres_sets_an_upper_distance_threshold() {
    let threshold = |tenths: f64| {
        ModTag::MultiplierThreshold(MultiplierThresholdTag {
            var: "enemyDistance".to_owned(),
            threshold: Some(tenths),
            upper: true,
            ..MultiplierThresholdTag::default()
        })
    };
    let m = single("30% increased Stun Buildup against enemies within 2 metres");
    assert_eq!(
        (m.name.as_str(), m.mod_type, &m.value),
        (
            "EnemyHeavyStunBuildup",
            ModType::Inc,
            &ModValue::Number(30.0)
        )
    );
    assert_eq!(m.tags, [threshold(20.0)]);
    let m = single("30% increased Stun Buildup against enemies within 1 metre");
    assert_eq!(m.tags, [threshold(10.0)]);
}
