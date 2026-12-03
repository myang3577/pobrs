//! Parser tests for life loss prevention and armour break wordings.

use pob_core::mod_db::{ModTag, ModType, ModValue, PerStatTag};
use pob_poe2::mod_parser::parse_mod;

use crate::{assert_base, assert_inc};

#[test]
fn life_loss_prevented_then_lost_over_time_sets_prevented_and_lost_shares() {
    let line = "When taking damage from Hits, 20% of Life Loss is prevented, then 150% of Life Loss prevented this way is Lost over 4 seconds";
    let result = parse_mod(line);
    assert_eq!(result.unparsed_remainder, None);
    let shares: Vec<_> = result
        .mods
        .iter()
        .map(|m| (m.name.as_str(), m.mod_type, m.value.clone()))
        .collect();
    assert_eq!(
        shares,
        [
            ("LifeLossPrevented", ModType::Base, ModValue::Number(20.0)),
            ("LifeLossLost", ModType::Base, ModValue::Number(150.0)),
        ]
    );
}

#[test]
fn armour_break_wordings_name_the_break_and_fully_broken_effect() {
    assert_inc("Break 10% increased Armour", "ArmourBreakPerHit", 10.0);
    assert_inc(
        "15% increased effect of Fully Broken Armour",
        "FullyBrokenArmourEffect",
        15.0,
    );
}

#[test]
fn critical_hits_ignore_non_negative_resistances_only_on_critical_strikes() {
    let result = parse_mod("Critical Hits ignore non-negative Enemy Monster Elemental Resistances");
    assert_eq!(result.unparsed_remainder, None);
    assert_eq!(result.mods.len(), 1);
    assert_eq!(result.mods[0].name, "IgnoreNonNegativeEleRes");
    assert_eq!(result.mods[0].value, ModValue::Bool(true));
    assert_eq!(
        result.mods[0].tags,
        vec![ModTag::condition("CriticalStrike")]
    );
    let frozen = parse_mod("Hits ignore non-negative Elemental Resistances of Frozen Enemies");
    assert_eq!(frozen.unparsed_remainder, None);
    assert_eq!(
        frozen.mods[0].tags,
        vec![ModTag::ActorCondition {
            actor: Some("enemy".to_owned()),
            var: Some("Frozen".to_owned()),
            neg: false,
        }]
    );
}

#[test]
fn curse_limit_and_ailment_threshold_wordings() {
    assert_base("You can apply an additional Curse", "EnemyCurseLimit", 1.0);
    assert_base("You can apply one fewer Curse", "EnemyCurseLimit", -1.0);
    let result = parse_mod("Gain 100% of Evasion Rating as extra Ailment Threshold");
    assert_eq!(result.unparsed_remainder, None);
    assert_eq!(result.mods.len(), 1);
    assert_eq!(result.mods[0].name, "AilmentThreshold");
    assert_eq!(result.mods[0].tags.len(), 1);
}

#[test]
fn global_armour_evasion_and_energy_shield_excludes_ward() {
    let result = parse_mod("15% increased Global Armour, Evasion and Energy Shield");
    assert_eq!(result.unparsed_remainder, None);
    let names: Vec<_> = result.mods.iter().map(|m| m.name.as_str()).collect();
    assert_eq!(names, ["Armour", "Evasion", "EnergyShield"]);
}

#[test]
fn majority_support_gem_colour_grants_ailment_immunity_under_a_condition() {
    for (line, flag, condition) in [
        (
            "Immune to Chill if a majority of your Socketed Support Gems are Blue",
            "ChillImmune",
            "MajorityBlueSocketedSupports",
        ),
        (
            "Immune to Ignite if a majority of your Socketed Support Gems are Red",
            "IgniteImmune",
            "MajorityRedSocketedSupports",
        ),
        (
            "Immune to Shock if a majority of your Socketed Support Gems are Green",
            "ShockImmune",
            "MajorityGreenSocketedSupports",
        ),
    ] {
        let result = parse_mod(line);
        let found: Vec<_> = result
            .mods
            .iter()
            .filter(|m| m.name == flag && m.tags.contains(&ModTag::condition(condition)))
            .collect();
        assert_eq!(
            (result.unparsed_remainder, found.len()),
            (None, 1),
            "{line}"
        );
    }
}

#[test]
fn light_stun_immunity_and_self_ailment_effect_wordings() {
    crate::assert_names("Cannot be Light Stunned", &["StunImmune"]);
    assert_inc(
        "30% reduced Effect of Chill on you",
        "SelfChillEffect",
        -30.0,
    );
    assert_inc(
        "20% increased Effect of Shock on you",
        "SelfShockEffect",
        20.0,
    );
    assert_inc(
        "20% reduced Effect of Freeze on you",
        "SelfFreezeEffect",
        -20.0,
    );
}

#[test]
fn cannot_be_chilled_or_frozen_sets_both_immunities() {
    let result = parse_mod("You cannot be Chilled or Frozen");
    assert!(result.is_complete());
    let names: Vec<&str> = result.mods.iter().map(|m| m.name.as_str()).collect();
    assert_eq!(names, ["ChillImmune", "FreezeImmune"]);
}

#[test]
fn per_shield_defence_wording_sums_armour_and_evasion_and_requires_a_shield() {
    let result =
        parse_mod("4% increased Attack Damage per 75 Item Armour and Evasion on Equipped Shield");
    assert_eq!(result.unparsed_remainder, None);
    assert_eq!(result.mods.len(), 1);
    let damage = &result.mods[0];
    assert_eq!(damage.name, "Damage");
    let expected = PerStatTag {
        stat_list: vec![
            "ArmourOnWeapon 2".to_owned(),
            "EvasionOnWeapon 2".to_owned(),
        ],
        div: Some(75.0),
        ..PerStatTag::default()
    };
    assert_eq!(
        damage.tags,
        vec![ModTag::PerStat(expected), ModTag::condition("UsingShield")]
    );
}
