//! Lines that set skill, offering, and attribute flags.

use pob_core::mod_db::{
    KeywordFlags, Mod, ModFlags, ModTag, ModType, ModValue, MultiplierTag, PerStatTag,
};
use pob_poe1::calc::skill_type_id;

use crate::support::{assert_mod, parse_complete, single};

#[test]
fn skill_subjects_parse_projectiles_chain_and_ranged_attack_crit() {
    assert_mod(
        "Skills fire 2 additional Projectiles",
        "ProjectileCount",
        ModType::Base,
        2.0,
    );
    assert_mod("Skills Chain +1 times", "ChainCountMax", ModType::Base, 1.0);
    let crit = assert_mod(
        "Projectile Attack Skills have 50% increased Critical Strike Chance",
        "CritChance",
        ModType::Inc,
        50.0,
    );
    assert_eq!(crit.flags, ModFlags::NONE);
    assert!(matches!(
        crit.tags.as_slice(),
        [ModTag::SkillType { skill_type, .. }] if *skill_type == skill_type_id("RangedAttack")
    ));
    assert_eq!(
        single("Increases and Reductions to Projectile Speed also apply to Damage with Bows").name,
        "ProjectileSpeedAppliesToBowDamage"
    );
}

#[test]
fn offerings_also_affect_you_lines_clear_buff_not_player() {
    for (line, skills) in [
        (
            "Your Offering Skills also affect you",
            &[
                "Bone Offering",
                "Flesh Offering",
                "Spirit Offering",
                "Blood Offering",
            ][..],
        ),
        (
            "Offering Skills Triggered this way also affect you",
            &["Bone Offering", "Flesh Offering", "Spirit Offering"][..],
        ),
    ] {
        let m = single(line);
        assert_eq!(m.name, "ExtraSkillMod", "{line}");
        assert_eq!(m.mod_type, ModType::List, "{line}");
        assert!(
            m.tags.iter().any(|t| matches!(
                t,
                ModTag::SkillName(tag) if tag.skill_names == skills
            )),
            "{line}"
        );
        assert!(
            matches!(
                &m.value,
                ModValue::ListEntry(entry)
                    if matches!(entry.get("mod"), Some(ModValue::Text(inner))
                        if inner.contains("buffNotPlayer") && inner.contains("false"))
            ),
            "{line}"
        );
    }
}

#[test]
fn inherent_attribute_bonus_lines_set_flags() {
    for (line, flag) in [
        (
            "Gain no inherent bonuses from Attributes",
            "NoAttributeBonuses",
        ),
        (
            "Gain no inherent bonuses from Strength",
            "NoStrengthAttributeBonuses",
        ),
        (
            "Gain no inherent bonuses from Dexterity",
            "NoDexterityAttributeBonuses",
        ),
        (
            "Gain no inherent bonuses from Intelligence",
            "NoIntelligenceAttributeBonuses",
        ),
        (
            "Strength provides no bonus to Maximum Life",
            "NoStrBonusToLife",
        ),
    ] {
        assert_eq!(single(line).name, flag, "{line}");
    }
}

fn unwrap_minion_mod(outer: &Mod) -> Result<Mod, Box<dyn std::error::Error>> {
    assert_eq!(
        (outer.name.as_str(), outer.mod_type),
        ("MinionModifier", ModType::List)
    );
    let ModValue::ListEntry(entry) = &outer.value else {
        return Err("expected MinionModifier list entry".into());
    };
    let Some(ModValue::Text(raw)) = entry.get("mod") else {
        return Err("expected wrapped modifier JSON".into());
    };
    Ok(serde_json::from_str(raw)?)
}

#[test]
fn minion_and_golem_prefixes_wrap_as_minion_modifiers() -> Result<(), Box<dyn std::error::Error>> {
    let gain = single("Minions gain 20% of Physical Damage as Extra Fire Damage");
    assert_eq!(gain.tags, [] as [ModTag; 0]);
    let gain_inner = unwrap_minion_mod(&gain)?;
    assert_eq!(
        (
            gain_inner.name.as_str(),
            gain_inner.mod_type,
            gain_inner.value.as_number()
        ),
        ("PhysicalDamageGainAsFire", ModType::Base, Some(20.0))
    );

    let life = single("Minions have 30% increased maximum Life");
    let life_inner = unwrap_minion_mod(&life)?;
    assert_eq!(
        (
            life_inner.name.as_str(),
            life_inner.mod_type,
            life_inner.value.as_number()
        ),
        ("Life", ModType::Inc, Some(30.0))
    );

    let golem_tag = [ModTag::SkillType {
        skill_type: skill_type_id("Golem"),
        neg: false,
    }];
    for (line, name, val) in [
        ("Golems have 25% increased maximum Life", "Life", 25.0),
        ("Summoned Golems deal 15% increased Damage", "Damage", 15.0),
    ] {
        let outer = single(line);
        assert_eq!(outer.tags, golem_tag, "{line}");
        let inner = unwrap_minion_mod(&outer)?;
        assert_eq!(
            (inner.name.as_str(), inner.mod_type, inner.value.as_number()),
            (name, ModType::Inc, Some(val)),
            "{line}"
        );
    }
    Ok(())
}

#[test]
fn ally_redirect_specials_parse_specter_totem_and_void_spawn_lines() {
    for line in [
        "10% of Damage from Hits is taken from your Spectres' Life before you",
        "10% of Damage from Hits is taken from your Raised Spectres' Life before you",
    ] {
        let m = assert_mod(line, "takenFromSpectresBeforeYou", ModType::Base, 10.0);
        assert_eq!(m.tags, [] as [ModTag; 0], "{line}");
    }
    let totem = assert_mod(
        "15% of Damage from Hits is taken from your nearest Totem's Life before you",
        "takenFromTotemsBeforeYou",
        ModType::Base,
        15.0,
    );
    assert_eq!(totem.tags, [ModTag::condition("HaveTotem")]);
    let void_spawn = assert_mod(
        "4% of Damage from Hits is taken from Void Spawns' Life before you per Void Spawn",
        "takenFromVoidSpawnBeforeYou",
        ModType::Base,
        4.0,
    );
    assert_eq!(
        void_spawn.tags,
        [ModTag::PerStat(PerStatTag {
            stat: "ActiveVoidSpawnLimit".to_owned(),
            ..PerStatTag::default()
        })]
    );
}

#[test]
fn per_minion_limit_and_non_vaal_tags_parse_completely() {
    for line in [
        "1% additional Physical Damage Reduction per Minion, up to 10%",
        "1% additional Physical Damage Reduction per Minion, up to a maximum of 10%",
    ] {
        let m = assert_mod(line, "PhysicalDamageReduction", ModType::Base, 1.0);
        assert_eq!(
            m.tags,
            [ModTag::Multiplier(MultiplierTag {
                var: "SummonedMinion".to_owned(),
                limit: Some(10.0),
                limit_total: true,
                ..MultiplierTag::default()
            })],
            "{line}"
        );
    }
    let non_vaal = assert_mod(
        "2% increased Damage per Minion from your Non-Vaal Skills",
        "Damage",
        ModType::Inc,
        2.0,
    );
    assert_eq!(non_vaal.tags, [ModTag::multiplier("NonVaalSummonedMinion")]);
}

#[test]
fn maximum_intensity_lines_raise_the_intensity_limit() {
    for line in [
        "Skills supported by Intensify have +2 to maximum Intensity",
        "Spells which can gain Intensity have +1 to maximum Intensity",
    ] {
        assert_eq!(single(line).name, "Multiplier:IntensityLimit", "{line}");
    }
}

#[test]
fn skills_socketed_in_a_slot_are_supported_by_a_gem() {
    let m = single("Skills Socketed in your Helmet are Supported by level 20 Minefield");
    assert_eq!(m.name, "ExtraSupport");
    assert!(matches!(
        &m.value,
        ModValue::ListEntry(entry)
            if matches!(entry.get("name"), Some(ModValue::Text(name)) if name.eq_ignore_ascii_case("Minefield"))
                && matches!(entry.get("applies_to_granted_skills"), Some(ModValue::Bool(true)))
    ));
    assert!(m.tags.iter().any(|t| matches!(
        t,
        ModTag::SocketedIn(tag) if tag.slot_name.as_deref() == Some("Helmet")
    )));
}

#[test]
fn elemental_and_chaos_skill_subjects_set_keyword_and_spell_flags() {
    use pob_core::mod_db::KeywordFlags;

    let chaos = assert_mod(
        "Chaos Skills have 40% increased Skill Effect Duration",
        "Duration",
        ModType::Inc,
        40.0,
    );
    assert_eq!(chaos.keyword_flags, KeywordFlags::CHAOS);
    assert_eq!(chaos.flags, ModFlags::NONE);
    // `^lightning spells [hd][ae][va][el] a? ?` also skips the article.
    let spell = assert_mod(
        "Lightning Spells have a 10% chance to Shock",
        "EnemyShockChance",
        ModType::Base,
        10.0,
    );
    assert_eq!(spell.keyword_flags, KeywordFlags::LIGHTNING);
    assert!(spell.flags.contains(ModFlags::SPELL));
}

#[test]
fn penetrates_of_enemy_resistances_uses_the_penetration_form() {
    let m = assert_mod(
        "Attack Damage Penetrates 10% of Enemy Elemental Resistances",
        "ElementalPenetration",
        ModType::Base,
        10.0,
    );
    assert_eq!(m.flags, ModFlags::ATTACK);
}

#[test]
fn projectile_distance_ramps_scale_damage_with_hits() {
    use pob_core::mod_db::KeywordFlags;

    let ramp = ModTag::DistanceRamp {
        ramp: vec![(35.0, 0.0), (70.0, 1.0)],
    };
    let inc = assert_mod(
        "Projectiles gain Damage as they travel farther, dealing up to 50% increased Damage \
         with Hits to targets",
        "Damage",
        ModType::Inc,
        50.0,
    );
    assert_eq!(inc.flags, ModFlags::HIT | ModFlags::PROJECTILE);
    assert_eq!(inc.tags, std::slice::from_ref(&ramp));
    let more = assert_mod(
        "Projectiles gain Damage as they travel farther, dealing up to 30% more Damage with \
         Hits and Ailments",
        "Damage",
        ModType::More,
        30.0,
    );
    assert_eq!(
        more.keyword_flags,
        KeywordFlags::HIT | KeywordFlags::AILMENT
    );
    assert_eq!(more.tags, [ramp]);
}

#[test]
fn physical_damage_reduction_ignore_and_reflect_immunity_lines() {
    assert_mod(
        "Hits have 25% chance to ignore Enemy Physical Damage Reduction",
        "ChanceToIgnoreEnemyPhysicalDamageReduction",
        ModType::Base,
        25.0,
    );
    let ignore = single("Hits ignore Enemy Physical Damage Reduction");
    assert_eq!(ignore.name, "IgnoreEnemyPhysicalDamageReduction");
    assert_eq!(ignore.value, ModValue::Bool(true));
    for (line, name) in [
        (
            "Cannot take Reflected Physical Damage",
            "PhysicalReflectedDamageTaken",
        ),
        (
            "Cannot take Reflected Elemental Damage",
            "ElementalReflectedDamageTaken",
        ),
    ] {
        let m = assert_mod(line, name, ModType::More, -100.0);
        assert!(m.tags.contains(&ModTag::Unscalable), "line: {line}");
    }
}

#[test]
fn per_socket_color_lines_use_the_slot_socket_multiplier() {
    for (color, var) in [
        ("Red", "RedSocketIn{SlotName}"),
        ("Green", "GreenSocketIn{SlotName}"),
        ("Blue", "BlueSocketIn{SlotName}"),
        ("White", "WhiteSocketIn{SlotName}"),
    ] {
        let line = format!("Adds 1 to 10 Lightning Damage to Attacks per {color} Socket");
        let mods = parse_complete(&line).mods;
        assert!(
            mods.iter().all(|m| m.tags.iter().any(|t| matches!(
                t,
                ModTag::Multiplier(MultiplierTag { var: v, .. }) if v == var
            ))),
            "line: {line}"
        );
    }
}

#[test]
fn disabled_skill_lines_set_disable_and_enable_flags() {
    let mods = parse_complete("Aura Skills other than Purity of Fire are Disabled").mods;
    assert_eq!(mods.len(), 2, "{mods:?}");
    let [disable, enable] = mods.as_slice() else {
        return;
    };
    assert_eq!(disable.name, "DisableSkill");
    assert!(disable.tags.iter().any(|t| matches!(
        t,
        ModTag::SkillType {
            skill_type,
            neg: false
        } if *skill_type == skill_type_id("Aura")
    )));
    assert!(disable.tags.iter().any(|t| matches!(
        t,
        ModTag::SkillType {
            skill_type,
            neg: true
        } if *skill_type == skill_type_id("RemoteMined")
    )));
    assert_eq!(enable.name, "EnableSkill");
    assert!(matches!(
        enable.tags.as_slice(),
        [ModTag::SkillName(tag)] if tag.skill_names == ["purity of fire"]
    ));
    let warcry = single("Your Warcries are disabled");
    assert_eq!(warcry.name, "DisableSkill");
    assert!(matches!(
        warcry.tags.as_slice(),
        [ModTag::SkillType {
            skill_type,
            neg: false
        }] if *skill_type == skill_type_id("Warcry")
    ));
}

#[test]
fn skill_named_curse_effect_lines_tag_the_curse() {
    for (line, mod_type, value) in [
        ("50% less Punishment Curse Effect", ModType::More, -50.0),
        ("20% increased Punishment Curse Effect", ModType::Inc, 20.0),
    ] {
        let m = assert_mod(line, "CurseEffect", mod_type, value);
        assert!(
            matches!(m.tags.as_slice(), [ModTag::SkillName(tag)] if tag.skill_names == ["Punishment"]),
            "{line}"
        );
    }
}

#[test]
fn war_of_attrition_scales_with_enemy_presence_seconds() {
    let m = assert_mod(
        "Deal 1% more Damage with Hits and Ailments to Rare and Unique Enemies for each second \
         they've ever been in your Presence, up to a maximum of 100%",
        "Damage",
        ModType::More,
        1.0,
    );
    assert_eq!(m.keyword_flags, KeywordFlags::HIT | KeywordFlags::AILMENT);
    assert!(m.tags.iter().any(|t| matches!(
        t,
        ModTag::Multiplier(MultiplierTag { var, actor: Some(actor), limit: Some(limit), .. })
            if var == "EnemyPresenceSeconds" && actor == "enemy" && (*limit - 100.0).abs() < 1e-9
    )));
}

#[test]
fn minion_weapon_and_unique_lines_wrap_as_minion_modifiers()
-> Result<(), Box<dyn std::error::Error>> {
    for (line, name) in [
        (
            "Minions' Base Attack Critical Strike Chance is equal to the Critical Strike Chance of your Main Hand Weapon",
            "AttackCritIsEqualToParentMainHand",
        ),
        (
            "Minions have 5% chance to deal Double Damage while they are on Full Life",
            "DoubleDamageChance",
        ),
        (
            "Minions have a 12% chance to Impale on Hit with Attacks",
            "ImpaleChance",
        ),
        (
            "Minions have 50% increased Critical Strike Chance per Maximum Power Charge you have",
            "CritChance",
        ),
    ] {
        assert_eq!(unwrap_minion_mod(&single(line))?.name, name, "{line}");
    }
    let crit = unwrap_minion_mod(&single(
        "Minions have 50% increased Critical Strike Chance per Maximum Power Charge you have",
    ))?;
    assert!(matches!(&crit.tags[0], ModTag::Multiplier(tag)
        if tag.var == "PowerChargeMax" && tag.actor.as_deref() == Some("parent")));
    let attack_time = single(
        "Non-Spectre Minions' Base Attack time is equal to the Attack time of your Main Hand Weapon",
    );
    assert_eq!(
        attack_time.name,
        "NonSpectreMinionsUseParentMainHandAttackTime"
    );
    let whispers = parse_complete(
        "Minions can hear the whispers for 5 seconds after they deal a Critical Strike",
    );
    assert_eq!(whispers.mods.len(), 3);
    assert!(whispers.mods.iter().all(|m| m.name == "ExtraSkillMod"));
    Ok(())
}
