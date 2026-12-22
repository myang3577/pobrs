//! Evasion, overcapped resistance, gem level, and effect scaling lines.

use std::collections::BTreeMap;

use crate::support::parse_mod;
use pob_core::mod_db::{KeywordFlags, Mod, ModStore, ModTag, ModType, ModValue};

#[test]
fn hits_cannot_be_evaded() {
    let result = parse_mod("Hits can't be Evaded");
    assert!(result.is_complete());
    assert_eq!(result.mods[0].name, "CannotBeEvaded");
}

#[test]
fn armor_is_increased_by_overcapped_resistance() {
    let result = parse_mod("Armour is increased by Overcapped Fire Resistance");
    assert!(result.is_complete());
    let m = &result.mods[0];
    assert_eq!(m.name, "ArmourIncreasedByOvercappedFireRes");
    assert_eq!(m.mod_type, ModType::Flag);
}

#[test]
fn gem_level_lines_become_gem_properties() {
    for (line, keyword, value) in [
        ("+1 to Level of all Spell Skill Gems", "spell skill", 1.0),
        ("+2 to Level of all Minion Skill Gems", "minion skill", 2.0),
        ("+1 to Level of all Skill Gems", "skill", 1.0),
    ] {
        let result = parse_mod(line);
        assert!(result.is_complete(), "{line}");
        let entry = match &result.mods[0].value {
            ModValue::ListEntry(entry) => entry.clone(),
            _ => BTreeMap::new(),
        };
        let expected = Some(ModValue::Text(keyword.to_owned()));
        assert_eq!(entry.get("keyword").cloned(), expected, "{line}");
        let expected = Some(ModValue::Number(value));
        assert_eq!(entry.get("value").cloned(), expected, "{line}");
    }
}

#[test]
fn aura_and_flask_effect_lines() {
    let aura = parse_mod("Auras from your Skills have 8% increased Effect on you");
    assert_eq!(aura.mods[0].name, "SkillAuraEffectOnSelf");
    let flask = parse_mod("Flasks applied to you have 5% increased Effect");
    assert_eq!(flask.mods[0].name, "FlaskEffect");
    assert_eq!(flask.mods[0].value.as_number(), Some(5.0));
}

#[test]
fn oracle_diagnosed_item_and_ascendancy_lines() {
    let overcap_mana = parse_mod("Mana is increased by 50% of Overcapped Lightning Resistance");
    assert!(overcap_mana.is_complete());
    assert_eq!(
        overcap_mana.mods[0].name,
        "ManaIncreasedByOvercappedLightningRes"
    );
    assert_eq!(overcap_mana.mods[1].name, "Mana");
    assert_eq!(overcap_mana.mods[1].value.as_number(), Some(0.5));

    let skill_aura = parse_mod("Determination has 19% increased Aura Effect");
    assert!(skill_aura.is_complete());
    assert_eq!(skill_aura.mods[0].name, "AuraEffect");

    let local_flask = parse_mod("70% increased effect");
    assert!(local_flask.is_complete());
    assert_eq!(local_flask.mods[0].name, "LocalEffect");

    let curses = parse_mod("65% reduced Effect of Curses on you during Effect");
    assert!(curses.mods.iter().all(|m| m.name != "LocalEffect"));

    let chieftain = parse_mod(
        "Modifiers to Fire Resistance also apply to Cold and Lightning Resistances at 50% of their Value",
    );
    assert!(chieftain.is_complete());
    assert_eq!(chieftain.mods.len(), 2);

    let watcher =
        parse_mod("30% increased Energy Shield Recovery Rate while affected by Discipline");
    assert!(watcher.is_complete());
    assert_eq!(watcher.mods[0].name, "EnergyShieldRecoveryRate");

    let rt = parse_mod("Resolute Technique");
    assert!(rt.is_complete());
    assert!(rt.mods.iter().any(|m| m.name == "Keystone"));
}

#[test]
fn real_build_mod_parser_rules_and_uncapped_res() {
    let crit_red = parse_mod("You take 50% reduced Extra Damage from Critical Strikes");
    assert!(crit_red.is_complete());
    assert_eq!(crit_red.mods[0].name, "ReduceCritExtraDamage");
    assert_eq!(crit_red.mods[0].value.as_number(), Some(50.0));

    let no_crit = parse_mod("Take no Extra Damage from Critical Strikes");
    assert!(no_crit.is_complete());
    assert_eq!(no_crit.mods[0].value.as_number(), Some(100.0));

    let fire_regen = parse_mod("Regenerate 1 Life per second for each 1% Uncapped Fire Resistance");
    assert!(fire_regen.is_complete());
    assert_eq!(fire_regen.mods[0].name, "LifeRegen");
    assert!(
        matches!(&fire_regen.mods[0].tags[0], ModTag::PerStat(t) if t.stat == "FireResistTotal")
    );

    let unreserved = parse_mod("+1 to Armour per 10 Unreserved Maximum Mana");
    assert!(unreserved.is_complete());
    assert_eq!(unreserved.mods[0].name, "Armour");
    assert!(
        matches!(&unreserved.mods[0].tags[0], ModTag::PerStat(t) if t.stat == "ManaUnreserved" && t.div == Some(10.0))
    );

    let tattoo = parse_mod("+30 to maximum Mana per Allocated Journey Tattoo of the Mind");
    assert!(tattoo.is_complete());
    assert_eq!(tattoo.mods.len(), 2);

    let pt = parse_mod("40% more Attack Damage if Accuracy Rating is higher than Maximum Life");
    assert!(pt.is_complete());
    for (m, hand) in pt.mods.iter().zip(["MainHand", "OffHand"]) {
        let tags = [
            ModTag::condition(&format!("{hand}AccRatingHigherThanMaxLife")),
            ModTag::condition(&format!("{hand}Attack")),
        ];
        assert_eq!((m.name.as_str(), &m.tags[..]), ("Damage", &tags[..]));
    }

    let mb =
        parse_mod("Leftmost 4 Magic Utility Flasks constantly apply their Flask Effects to you");
    assert!(mb.is_complete());
    assert_eq!(mb.mods[0].name, "LeftActiveMagicUtilityFlasks");
    assert_eq!(mb.mods[0].value.as_number(), Some(4.0));

    let cost_eff = parse_mod("25% increased Cost Efficiency of Skills");
    assert!(cost_eff.is_complete());
    assert_eq!(cost_eff.mods[0].name, "CostEfficiency");

    let action = parse_mod("10% increased Action Speed");
    assert!(action.is_complete());
    assert_eq!(action.mods[0].name, "ActionSpeed");

    let min_l = parse_mod("50% less Minimum Lightning Damage");
    assert!(min_l.is_complete());
    assert_eq!(min_l.mods[0].name, "MinLightningDamage");
}

#[test]
fn attack_cast_and_movement_speed_lines_grant_both_stats() {
    let result = parse_mod("6% increased Attack, Cast and Movement Speed while you have Onslaught");
    assert!(result.is_complete());
    let names: Vec<&str> = result.mods.iter().map(|m| m.name.as_str()).collect();
    assert_eq!(names, ["Speed", "MovementSpeed"]);
    assert!(result.mods.iter().all(|m| {
        m.tags
            .iter()
            .any(|t| matches!(t, ModTag::Condition { var, .. } if var == "Onslaught"))
    }));
}

#[test]
fn staff_socket_color_lines_need_both_sockets_and_a_staff() {
    let result =
        parse_mod("12% increased maximum Life if your equipped staff has a red and blue socket");
    assert!(result.is_complete());
    let tags = &result.mods[0].tags;
    let thresholds = tags
        .iter()
        .filter(|t| matches!(t, ModTag::MultiplierThreshold(_)))
        .count();
    assert_eq!(thresholds, 2);
    assert!(
        tags.iter()
            .any(|t| matches!(t, ModTag::Condition { var, .. } if var == "UsingStaff"))
    );
}

#[test]
fn golem_and_herald_buff_effect_lines_scale_buffs_of_their_skill_type() {
    for (line, skill_type) in [
        (
            "20% increased Effect of Buffs granted by your Golems",
            pob_poe1::calc::skill_type_id("Golem"),
        ),
        (
            "66% increased Effect of Herald Buffs on you",
            pob_poe1::calc::skill_type_id("Herald"),
        ),
    ] {
        let result = parse_mod(line);
        assert!(result.is_complete(), "{line}");
        let m = &result.mods[0];
        assert_eq!((m.name.as_str(), m.mod_type), ("BuffEffect", ModType::Inc));
        assert!(
            m.tags.iter().any(
                |t| matches!(t, ModTag::SkillType { skill_type: s, neg: false } if *s == skill_type)
            ),
            "{line}"
        );
    }
}

#[test]
fn accuracy_versus_enemy_lines_target_accuracy_vs_enemy_not_plain_accuracy() {
    for (line, mod_type, val) in [
        (
            "50% more Accuracy Rating at Close Range",
            ModType::More,
            50.0,
        ),
        (
            "20% increased Accuracy Rating at Close Range",
            ModType::Inc,
            20.0,
        ),
        (
            "50% more Accuracy Rating against Marked Enemy",
            ModType::More,
            50.0,
        ),
        (
            "30% increased Accuracy Rating against Unique Enemies",
            ModType::Inc,
            30.0,
        ),
        (
            "+150 to Accuracy against Bleeding Enemies",
            ModType::Base,
            150.0,
        ),
    ] {
        let result = parse_mod(line);
        assert!(result.is_complete(), "{line}");
        assert_eq!(result.mods.len(), 1, "{line}");
        let m = &result.mods[0];
        assert_eq!(m.name, "AccuracyVsEnemy", "{line}");
        assert_eq!(m.mod_type, mod_type, "{line}");
        assert_eq!(m.value.as_number(), Some(val), "{line}");
    }
}

#[test]
fn golem_buff_effect_scales_the_named_golem_skill() {
    let result = parse_mod("39% increased Effect of the Buff granted by your Chaos Golems");
    assert!(result.is_complete());
    let m = &result.mods[0];
    assert_eq!((m.name.as_str(), m.mod_type), ("BuffEffect", ModType::Inc));
    assert!(matches!(
        &m.tags[0],
        ModTag::SkillName(tag) if tag.skill_names == ["Summon Chaos Golem"] && tag.include_transfigured
    ));
}

#[test]
fn spell_suppression_also_applies_to_elemental_ailment_avoidance() {
    let result = parse_mod(
        "Modifiers to Chance to Suppress Spell Damage also apply to Chance to Avoid Elemental Ailments at 50% of their Value",
    );
    let mods = result.mods;
    assert_eq!(mods.len(), 2);
    assert_eq!(
        mods[0].name,
        "SpellSuppressionAppliesToAilmentAvoidancePercent"
    );
    assert_eq!(mods[1].name, "SpellSuppressionAppliesToAilmentAvoidance");
}

#[test]
fn additional_curse_while_affected_by_an_aura_raises_the_curse_limit() {
    let result = parse_mod("You can apply an additional Curse while affected by Malevolence");
    assert!(result.is_complete());
    let m = &result.mods[0];
    assert_eq!(
        (m.name.as_str(), m.mod_type),
        ("EnemyCurseLimit", ModType::Base)
    );
    assert!(matches!(&m.tags[0], ModTag::Condition { var, .. } if var == "AffectedByMalevolence"));
}

#[test]
fn all_damage_can_ignite_sets_the_flag_of_each_other_type() {
    for line in ["All Damage can Ignite", "All Damage with Hits can Ignite"] {
        let result = parse_mod(line);
        assert!(result.is_complete(), "{line}");
        let names: Vec<&str> = result.mods.iter().map(|m| m.name.as_str()).collect();
        assert_eq!(
            names,
            [
                "PhysicalCanIgnite",
                "ColdCanIgnite",
                "LightningCanIgnite",
                "ChaosCanIgnite"
            ],
            "{line}"
        );
    }
}

#[test]
fn exposure_on_hit_line_gives_the_enemy_an_exposure() {
    let result = parse_mod("Inflict Fire Exposure on Hit, applying -13% to Fire Resistance");
    assert!(result.is_complete());
    let names: Vec<&str> = result.mods.iter().map(|m| m.name.as_str()).collect();
    assert_eq!(names, ["FireExposureChance", "EnemyModifier"]);
}

/// Parses a line that must be complete and returns its first modifier.
fn first_mod(line: &str) -> Mod {
    let result = parse_mod(line);
    assert!(result.is_complete(), "{line}");
    result.mods[0].clone()
}

#[test]
fn ignited_enemy_and_covered_in_ash_lines() {
    let taken = first_mod("Enemies Ignited by you during Effect take 8% increased Damage");
    assert_eq!(taken.name, "EnemyModifier");
    for (line, name) in [
        (
            "Left Ring slot: Cover Enemies in Ash for 5 seconds when you Ignite them",
            "CoveredInAshEffect",
        ),
        (
            "Right Ring slot: Cover Enemies in Frost for 5 seconds when you Freeze them",
            "CoveredInFrostEffect",
        ),
        ("Nearby Enemies are Covered in Ash", "CoveredInAshEffect"),
    ] {
        let m = first_mod(line);
        assert_eq!((m.name.as_str(), m.value.as_number()), (name, Some(20.0)));
    }
}

#[test]
fn exposure_you_inflict_lines() {
    for (line, name, value, mod_type) in [
        (
            "Exposure you inflict applies an extra -25% to the affected Resistance",
            "ExtraExposure",
            -25.0,
            ModType::Base,
        ),
        (
            "Fire Exposure you inflict applies an extra -5% to Fire Resistance",
            "ExtraFireExposure",
            -5.0,
            ModType::Base,
        ),
        (
            "Exposure you inflict applies at least -10% to the affected Resistance",
            "ExposureMin",
            -10.0,
            ModType::Override,
        ),
    ] {
        let m = first_mod(line);
        assert_eq!((m.name.as_str(), m.mod_type), (name, mod_type), "{line}");
        assert_eq!(m.value.as_number(), Some(value), "{line}");
    }
}

#[test]
fn damage_for_each_herald_affecting_you_scales_with_the_herald_count() {
    for line in [
        "15% increased Damage for each Herald affecting you",
        "15% increased Damage for each Herald Buff affecting you",
    ] {
        let m = first_mod(line);
        assert_eq!((m.name.as_str(), m.mod_type), ("Damage", ModType::Inc));
        assert!(matches!(&m.tags[0], ModTag::Multiplier(tag) if tag.var == "Herald"));
    }
}

#[test]
fn follow_through_applies_shared_global_limit_to_hits_and_ailments() {
    let lines = [
        "Projectiles deal 20% increased Damage with Hits and Ailments for each remaining Chain, up to a maximum of 100%",
        "Projectiles deal 15% increased Damage with Hits and Ailments for each remaining Chain, up to 100%",
    ];
    let mut db = pob_core::mod_db::ModDB::new();
    db.state.set_stat("ChainRemaining", 18.0);
    for line in lines {
        let m = first_mod(line);
        assert_eq!((m.name.as_str(), m.mod_type), ("Damage", ModType::Inc));
        assert_eq!(m.keyword_flags, KeywordFlags::HIT | KeywordFlags::AILMENT);
        assert!(m.tags.iter().any(|t| {
            *t == ModTag::GlobalLimit {
                limit: 100.0,
                key: "FollowThrough".to_owned(),
            }
        }));
        db.add_mod(m);
    }
    let proj = pob_poe1::calc::skill_type_id("Projectile");
    let proj_hit = pob_core::mod_db::EvalConfig {
        keyword_flags: KeywordFlags::HIT,
        skill_types: [proj].into_iter().collect(),
        ..pob_core::mod_db::EvalConfig::default()
    };
    let proj_poison = pob_core::mod_db::EvalConfig {
        keyword_flags: KeywordFlags::AILMENT | KeywordFlags::POISON,
        skill_types: [proj].into_iter().collect(),
        ..pob_core::mod_db::EvalConfig::default()
    };
    assert_eq!(db.sum(ModType::Inc, &["Damage"], &proj_hit), 100.0);
    assert_eq!(db.sum(ModType::Inc, &["Damage"], &proj_poison), 100.0);
    let non_proj = pob_core::mod_db::EvalConfig {
        keyword_flags: KeywordFlags::HIT,
        ..pob_core::mod_db::EvalConfig::default()
    };
    assert_eq!(db.sum(ModType::Inc, &["Damage"], &non_proj), 0.0);
}

#[test]
fn poison_specials_dot_multi_suffix_and_attribute_thresholds() {
    let toxicist = first_mod(
        "Poisons you inflict during any Flask Effect have 20% chance to deal 100% more Damage",
    );
    assert_eq!(
        (
            toxicist.name.as_str(),
            toxicist.mod_type,
            toxicist.value.as_number()
        ),
        ("Damage", ModType::More, Some(20.0))
    );
    assert_eq!(toxicist.keyword_flags, KeywordFlags::POISON);
    assert_eq!(toxicist.tags, [ModTag::condition("UsingFlask")]);

    let extra_poison = first_mod(
        "46% chance to inflict an additional Poison on the same Target when you inflict Poison",
    );
    assert_eq!(
        (
            extra_poison.name.as_str(),
            extra_poison.mod_type,
            extra_poison.value.as_number()
        ),
        ("AdditionalPoisonChance", ModType::Base, Some(46.0))
    );

    let dot_multi = first_mod("+5% to Damage over Time Multiplier for Poison per Frenzy Charge");
    assert_eq!(
        (
            dot_multi.name.as_str(),
            dot_multi.mod_type,
            dot_multi.value.as_number()
        ),
        ("DotMultiplier", ModType::Base, Some(5.0))
    );
    assert_eq!(
        dot_multi.keyword_flags,
        KeywordFlags::POISON | KeywordFlags::MATCH_ALL
    );

    let dex_dmg = first_mod("85% increased Damage with Poison if you have at least 300 Dexterity");
    assert_eq!(
        (
            dex_dmg.name.as_str(),
            dex_dmg.mod_type,
            dex_dmg.value.as_number()
        ),
        ("Damage", ModType::Inc, Some(85.0))
    );
    assert_eq!(
        dex_dmg.tags,
        [ModTag::StatThreshold(pob_core::mod_db::StatThresholdTag {
            stat: "Dex".to_owned(),
            threshold: 300.0,
            upper: false,
            threshold_stat: None,
        })]
    );

    let int_dur = first_mod("20% increased Poison Duration if you have at least 150 Intelligence");
    assert_eq!(
        (
            int_dur.name.as_str(),
            int_dur.mod_type,
            int_dur.value.as_number()
        ),
        ("EnemyPoisonDuration", ModType::Inc, Some(20.0))
    );
    assert_eq!(
        int_dur.tags,
        [ModTag::StatThreshold(pob_core::mod_db::StatThresholdTag {
            stat: "Int".to_owned(),
            threshold: 150.0,
            upper: false,
            threshold_stat: None,
        })]
    );
}
