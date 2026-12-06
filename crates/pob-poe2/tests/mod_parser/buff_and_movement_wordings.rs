//! Parser tests for Arcane Surge and skill movement penalty wordings.

use super::single;
use pob_core::mod_db::{KeywordFlags, ModFlags, ModTag, ModType, ModValue};

#[test]
fn arcane_surge_can_grant_life_regeneration_instead_of_mana_regeneration() {
    let line = "Arcane Surge grants more Life Regeneration Rate instead of Mana Regeneration Rate";
    assert_eq!(single(line).name, "ArcaneSurgeLifeRegen");
}

#[test]
fn chance_to_gain_arcane_surge_on_critical_hit_requires_crit_recently() {
    let parsed = single("5% chance to Gain Arcane Surge when you deal a Critical Hit");
    assert_eq!(parsed.name, "Condition:ArcaneSurge");
    assert_eq!(parsed.mod_type, ModType::Flag);
    assert_eq!(parsed.tags, vec![ModTag::condition("CritRecently")]);
}

#[test]
fn infusion_consumed_recently_condition_gates_spell_damage() {
    let parsed =
        single("12% increased Spell Damage if you have consumed an Elemental Infusion Recently");
    assert_eq!(parsed.name, "Damage");
    assert_eq!(parsed.flags, ModFlags::SPELL);
    assert_eq!(
        parsed.tags,
        vec![ModTag::condition("InfusionConsumedRecently")]
    );
}

#[test]
fn movement_speed_penalty_wordings_split_reduced_and_less() {
    let reduced = single("5% reduced Movement Speed Penalty from using Skills while moving");
    assert_eq!(reduced.name, "MovementSpeedPenalty");
    assert_eq!(reduced.mod_type, ModType::Inc);
    assert_eq!(reduced.value, ModValue::Number(-5.0));
    let less = single("30% less Movement Speed Penalty from using Skills while moving");
    assert_eq!(less.mod_type, ModType::More);
    assert_eq!(less.value, ModValue::Number(-30.0));
}

#[test]
fn triggered_skill_recently_condition_accepts_both_phrasings() {
    for line in [
        "10% increased Damage if you've triggered a skill recently",
        "10% increased Damage if you have triggered a skill recently",
    ] {
        let result = pob_poe2::mod_parser::parse_mod(line);
        assert_eq!(result.unparsed_remainder, None, "{line}");
        assert_eq!(result.mods.len(), 1, "{line}");
        assert!(
            result.mods[0].tags.iter().any(|t| matches!(
                t,
                ModTag::Condition { var, neg: false } if var == "TriggeredSkillRecently"
            )),
            "{line}"
        );
    }
}

#[test]
fn warcry_speed_applies_to_warcry_skills_only() {
    let parsed = single("19% increased Warcry Speed");
    assert_eq!(parsed.name, "WarcrySpeed");
    assert_eq!(parsed.mod_type, ModType::Inc);
    assert_eq!(parsed.value, ModValue::Number(19.0));
    assert_eq!(parsed.keyword_flags, KeywordFlags::WARCRY);
}
