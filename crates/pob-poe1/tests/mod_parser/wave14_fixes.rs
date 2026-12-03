//! Life cost and added chaos damage lines of the Runegraft of the Witchmark and Unlight
//! Silhouette, and the Brand Recall cooldown passives.

use pob_core::mod_db::ModTag;
use pob_core::mod_db::ModType::{self, Base, Inc};

use crate::support::{assert_mod, parse_complete, single};

#[test]
fn spells_cost_a_percentage_of_life() {
    let m = assert_mod("Spells Cost +8% of Life", "LifeCostBase", Base, 1.0);
    assert!(m.tags.iter().any(|t| matches!(
        t,
        ModTag::PercentStat(tag) if tag.stat == "Life" && tag.percent == Some(8.0) && tag.floor
    )));
}

#[test]
fn spells_deal_added_chaos_damage_from_maximum_life() {
    let result = parse_complete("Spells deal added Chaos Damage equal to 2% of your maximum Life");
    let names: Vec<_> = result.mods.iter().map(|m| m.name.as_str()).collect();
    assert_eq!(names, ["ChaosMin", "ChaosMax"]);
    for m in &result.mods {
        assert!(m.tags.iter().any(|t| matches!(
            t,
            ModTag::PercentStat(tag) if tag.stat == "Life" && tag.percent == Some(2.0)
        )));
    }
}

#[test]
fn life_cost_damage_needs_the_cost_to_be_affordable() {
    let result = parse_complete(
        "Skills gain added chaos damage equal to 40% of Life Cost, if Life Cost is not higher than the maximum you could spend",
    );
    assert_eq!(result.mods.len(), 2);
    for m in &result.mods {
        assert!(m.tags.iter().any(|t| matches!(
            t,
            ModTag::PercentStat(tag) if tag.stat == "LifeCost" && tag.floor
        )));
        assert!(m.tags.iter().any(|t| matches!(
            t,
            ModTag::StatThreshold(tag) if tag.stat == "LifeUnreservedAfterCost" && !tag.upper
        )));
    }
}

#[test]
fn brand_recall_cooldown_recovery_is_limited_to_the_skill() {
    let m = assert_mod(
        "Brand Recall has 20% increased Cooldown Recovery Rate",
        "CooldownRecovery",
        Inc,
        20.0,
    );
    assert!(m.tags.iter().any(|t| matches!(
        t,
        ModTag::SkillName(tag) if tag.skill_names == ["Brand Recall"]
    )));
}

#[test]
fn socket_colour_quality_line_sets_the_always_matches_flag() {
    let m = single("Gems Socketed always have the Quality bonus from Socket Colour");
    assert_eq!(m.name, "SocketAlwaysMatches");
    assert_eq!(m.mod_type, ModType::Flag);
}
