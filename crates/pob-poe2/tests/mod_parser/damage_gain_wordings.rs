//! Parser tests for damage gained as extra damage of another type.

use pob_core::mod_db::{ModTag, ModType};

use super::single;

#[test]
fn extra_damage_against_frozen_enemies_requires_the_enemy_state() {
    let m = single("Gain 25% of Cold Damage as Extra Fire Damage against Frozen Enemies");
    assert_eq!(m.name, "ColdDamageGainAsFire");
    assert_eq!(m.mod_type, ModType::Base);
    assert_eq!(
        m.tags,
        vec![ModTag::ActorCondition {
            actor: Some("enemy".to_owned()),
            var: Some("Frozen".to_owned()),
            neg: false,
        }]
    );
}

#[test]
fn extra_damage_against_heavy_stunned_and_electrocuted_enemies_requires_the_state() {
    for (line, name, state) in [
        (
            "Gain 25% of Physical Damage as Extra Fire Damage against Heavy Stunned Enemies",
            "PhysicalDamageGainAsFire",
            "HeavyStunned",
        ),
        (
            "Gain 25% of Physical Damage as Extra Lightning Damage against Electrocuted Enemies",
            "PhysicalDamageGainAsLightning",
            "Electrocuted",
        ),
    ] {
        let m = single(line);
        assert_eq!(m.name, name, "{line}");
        assert_eq!(
            m.tags,
            vec![ModTag::ActorCondition {
                actor: Some("enemy".to_owned()),
                var: Some(state.to_owned()),
                neg: false,
            }],
            "{line}"
        );
    }
}

#[test]
fn extra_damage_per_fired_grenade_type_is_limited_by_the_grenade_types() {
    let m = single(
        "Gain 4% of Damage as Extra Fire Damage for every different Grenade fired in the past 8 seconds",
    );
    assert_eq!(m.name, "DamageGainAsFire");
    assert_eq!(m.mod_type, ModType::Base);
    let tags: Vec<_> = m
        .tags
        .iter()
        .filter_map(|tag| match tag {
            ModTag::Multiplier(tag) => Some((tag.var.as_str(), tag.limit_var.as_deref())),
            _ => None,
        })
        .collect();
    assert_eq!(tags, [("DifferentGrenadeFired", Some("GrenadeTypes"))]);
}
