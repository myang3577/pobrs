//! Spell keyword flags, life costs, added chaos damage from life, and Brand Recall lines.

use pob_core::mod_db::KeywordFlags;
use pob_core::mod_db::ModTag;
use pob_core::mod_db::ModType::{Base, Inc};

use crate::support::{assert_mod, parse_complete};

#[test]
fn triggered_spells_use_the_spell_keyword_flag() {
    let m = assert_mod(
        "10% increased Damage with Triggered Spells",
        "Damage",
        Inc,
        10.0,
    );
    assert_eq!(m.keyword_flags, KeywordFlags::SPELL);
    assert_eq!(m.flags.bits(), 0);
    assert!(m.tags.iter().any(|t| matches!(t, ModTag::SkillType { .. })));
}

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
fn cost_scales_with_mana_spent_recently() {
    let m = assert_mod(
        "61% increased Cost of Skills for each 200 total Mana Spent Recently",
        "Cost",
        Inc,
        61.0,
    );
    assert!(m.tags.iter().any(|t| matches!(
        t,
        ModTag::Multiplier(tag) if tag.var == "ManaSpentRecently" && tag.div == Some(200.0)
    )));
}

#[test]
fn damage_scales_with_mana_spent_recently_up_to_a_limit() {
    let m = assert_mod(
        "17% increased Spell Damage for each 200 total Mana you have Spent Recently, up to 2000%",
        "Damage",
        Inc,
        17.0,
    );
    assert!(m.tags.iter().any(|t| matches!(
        t,
        ModTag::Multiplier(tag) if tag.var == "ManaSpentRecently" && tag.div == Some(200.0)
            && tag.limit == Some(2000.0) && tag.limit_total
    )));
}

#[test]
fn item_trigger_forms_do_not_inherit_supports() {
    use pob_core::mod_db::ModValue;
    for line in [
        "Cast Fireball on Hit",
        "Casts Fireball on Hit",
        "Attack with Fireball on Hit",
        "Attacks with Fireball on Hit",
        "Cast Fireball when Hit",
        "Attack with Fireball when Hit",
        "Attacks with Fireball when Hit",
        "Cast Fireball when your Skills or Minions Kill",
        "Attack with Fireball when you take a Critical Strike",
        "Attacks with Fireball when you take a Critical Strike",
    ] {
        let m = super::support::single(line);
        assert_eq!(m.name, "ExtraSkill", "{line}");
        assert!(
            matches!(m.value, ModValue::ListEntry(entry)
                if entry.get("noSupports") == Some(&ModValue::Bool(true))
                    && matches!(entry.get("skillName"), Some(ModValue::Text(name)) if name == "fireball")),
            "{line}"
        );
    }
}

#[test]
fn attack_modifiers_do_not_grant_triggered_skills() {
    for line in [
        "Attacks with this weapon inflict Hallowing Flame on Hit",
        "Attacks with Axes or Swords grant 1 Rage on Hit",
        "Attacks have 25% chance to Maim on Hit",
        "Attacks always Maim on Hit",
    ] {
        let mods = pob_poe1::mod_parser::parse_mod(line).mods;
        assert!(mods.iter().all(|m| m.name != "ExtraSkill"), "{line}");
    }
}

#[test]
fn rejected_trigger_phrases_fall_through_to_attack_ailment_chance() {
    for (ailment, stat) in [
        ("Poison", "PoisonChance"),
        ("Cause Bleeding", "BleedChance"),
    ] {
        let line = format!("Attacks have 25% chance to {ailment} on Hit");
        let modifier = assert_mod(&line, stat, Base, 25.0);
        assert!(modifier.flags.contains(pob_core::mod_db::ModFlags::ATTACK));
    }
}
