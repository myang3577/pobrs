//! Parser tests for life cost, presence exposure, and conditional wordings.

use pob_core::mod_db::{ModTag, ModType, ModValue};
use pob_poe2::mod_parser::parse_mod;

fn parse_complete(line: &str) -> Vec<pob_core::mod_db::Mod> {
    let result = parse_mod(line);
    assert_eq!(result.unparsed_remainder, None, "line: {line}");
    result.mods
}

#[test]
fn spell_damage_with_spells_that_cost_life_needs_a_life_cost() {
    let mods = parse_complete("40% increased Spell Damage with Spells that cost Life");
    assert_eq!(mods.len(), 1);
    assert!(mods[0].tags.iter().any(
        |tag| matches!(tag, ModTag::StatThreshold(t) if t.stat == "LifeCost" && (t.threshold - 1.0).abs() < 1e-9)
    ));
}

#[test]
fn spell_mana_cost_converted_to_life_cost_is_a_spell_hybrid_cost() {
    let mods = parse_complete("15% of Spell Mana Cost Converted to Life Cost");
    assert_eq!(mods[0].name, "HybridManaAndLifeCost_Life");
    assert_eq!(mods[0].value, ModValue::Number(15.0));
    assert!(
        mods[0]
            .tags
            .iter()
            .any(|tag| matches!(tag, ModTag::SkillType { neg: false, .. }))
    );
}

#[test]
fn presence_exposure_lists_the_three_elements() {
    let mods = parse_complete("Enemies in your Presence have Exposure");
    assert_eq!(mods.len(), 3);
    assert!(mods.iter().all(|m| m.name == "EnemyModifier"));
    let single = parse_complete("Enemies in your Presence have Fire Exposure");
    assert_eq!(single.len(), 1);
}

#[test]
fn elemental_damage_taken_and_channelling_threshold_parse() {
    let mods = parse_complete("10% less Elemental Damage taken");
    assert_eq!(mods[0].name, "ElementalDamageTaken");
    assert_eq!(mods[0].mod_type, ModType::More);
    let mods = parse_complete("50% increased Stun Threshold while Channelling");
    assert!(
        mods[0].tags.iter().any(
            |tag| matches!(tag, ModTag::Condition { var, neg: false } if var == "Channelling")
        )
    );
}

#[test]
fn triggered_spells_increased_spell_damage_needs_the_triggered_skill_type() {
    let mods = parse_complete("Triggered Spells deal 14% increased Spell Damage");
    assert_eq!(mods.len(), 1);
    assert_eq!(mods[0].name, "Damage");
    assert_eq!(mods[0].mod_type, ModType::Inc);
    assert_eq!(mods[0].value, ModValue::Number(14.0));
    // The tag requires the `Triggered` skill type; skill type ids are internal hashes.
    assert!(matches!(
        mods[0].tags.as_slice(),
        [ModTag::SkillType { neg: false, .. }]
    ));
}

#[test]
fn attack_skills_deal_increased_damage_sets_the_attack_keyword() {
    let mods = parse_complete("Attack Skills deal 10% increased Damage while holding a Shield");
    assert_eq!(mods.len(), 1);
    assert_eq!(mods[0].name, "Damage");
    assert_eq!(mods[0].value, ModValue::Number(10.0));
    assert_eq!(
        mods[0].keyword_flags,
        pob_core::mod_db::KeywordFlags::ATTACK
    );
    assert_eq!(mods[0].tags, vec![ModTag::condition("UsingShield")]);
}

fn enemy_modifier_names(line: &str) -> Vec<String> {
    parse_complete(line)
        .iter()
        .map(|m| match &m.value {
            ModValue::ListEntry(outer) => match outer.get("mod") {
                Some(ModValue::ListEntry(inner)) => match inner.get("name") {
                    Some(ModValue::Text(name)) => name.clone(),
                    _ => String::new(),
                },
                _ => String::new(),
            },
            _ => m.name.clone(),
        })
        .collect()
}

#[test]
fn exposure_on_hit_and_frozen_enemy_resistance_parse_as_enemy_modifiers() {
    assert_eq!(
        enemy_modifier_names(
            "Inflict Elemental Exposure on Hit, lowering Total Elemental Resistances by 60%"
        ),
        [
            "FireExposure",
            "Condition:CanApplyFireExposure",
            "ColdExposure",
            "Condition:CanApplyColdExposure",
            "LightningExposure",
            "Condition:CanApplyLightningExposure",
        ]
    );
    assert_eq!(
        enemy_modifier_names("Enemies Frozen by you have -8% to Cold Resistance"),
        ["ColdResist"]
    );
}

#[test]
fn doubled_mana_costs_and_rage_costs() {
    for line in ["Mana Costs are Doubled", "Doubles Mana Costs"] {
        let mods = parse_complete(line);
        assert_eq!(mods.len(), 1, "{line}");
        assert_eq!(mods[0].name, "ManaCost");
        assert_eq!(mods[0].mod_type, ModType::More);
        assert_eq!(mods[0].value, ModValue::Number(100.0));
    }
    let mods = parse_complete("Skills have +5 to Rage cost");
    let names: Vec<&str> = mods.iter().map(|m| m.name.as_str()).collect();
    assert_eq!(names, ["RageCostBase", "Condition:CanGainRage"]);
    assert_eq!(mods[0].value, ModValue::Number(5.0));

    let mods = parse_complete("Skills Cost +3 Rage");
    let names: Vec<&str> = mods.iter().map(|m| m.name.as_str()).collect();
    assert_eq!(names, ["RageCostBase"]);
    assert_eq!(mods[0].value, ModValue::Number(3.0));
}

#[test]
fn spells_cost_a_percentage_of_maximum_life() {
    let mods = parse_complete("Non-Channelling Spells cost an additional 7% of your maximum Life");
    assert_eq!(mods.len(), 1);
    assert_eq!(mods[0].name, "LifeCostBase");
    assert_eq!(mods[0].keyword_flags, pob_core::mod_db::KeywordFlags::SPELL);
    assert!(matches!(
        mods[0].tags.as_slice(),
        [
            ModTag::PercentStat(t),
            ModTag::SkillType { neg: true, .. }
        ] if t.stat == "Life" && t.percent == Some(7.0)
    ));
}

#[test]
fn rage_regeneration_wordings() {
    let mods = parse_complete("Regenerate 6% of your maximum Rage per second");
    assert_eq!(mods[0].name, "RageRegenPercent");
    let mods = parse_complete(
        "Increases and Reductions to Mana Regeneration Rate also apply to Rage Regeneration Rate",
    );
    assert_eq!(mods[0].name, "ManaRegenAppliesToRageRegen");
}

#[test]
fn lucky_hit_wordings_name_the_damage_type() {
    let mods = parse_complete("24% chance for Lightning Damage with Hits to be Lucky");
    assert_eq!(mods[0].name, "LightningLuckyHitsChance");
    assert_eq!(mods[0].value, ModValue::Number(24.0));
    assert_eq!(
        parse_complete("Your damage with Hits is Lucky")[0].name,
        "LuckyHitsChance"
    );
    assert_eq!(
        parse_complete("Cold damage with Hits is Lucky")[0].value,
        ModValue::Number(100.0)
    );
}

#[test]
fn non_channelling_spells_deal_damage_needs_a_spell_hit_without_channelling() {
    let mods =
        parse_complete("Non-Channelling Spells deal 6% increased Damage per 100 maximum Mana");
    assert_eq!(mods.len(), 1);
    assert_eq!(mods[0].name, "Damage");
    assert_eq!(mods[0].flags, pob_core::mod_db::ModFlags::SPELL);
    assert!(matches!(
        mods[0].tags.as_slice(),
        [ModTag::PerStat(t), ModTag::SkillType { neg: true, .. }]
            if t.stat == "Mana" && t.div == Some(100.0)
    ));
}
