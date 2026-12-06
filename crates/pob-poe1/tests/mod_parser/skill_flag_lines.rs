//! Lines that set skill, offering, and attribute flags.

use pob_core::mod_db::{Mod, ModFlags, ModTag, ModType, ModValue, MultiplierTag, PerStatTag};

use crate::support::{assert_mod, single};

#[test]
fn skill_subjects_parse_projectiles_chain_and_ranged_attack_crit() {
    assert_mod(
        "Skills fire 2 additional Projectiles",
        "ProjectileCount",
        ModType::Base,
        2.0,
    );
    for line in ["Skills Chain +1 times", "Skills Chain +1 time"] {
        assert_mod(line, "ChainCountMax", ModType::Base, 1.0);
    }
    let crit = assert_mod(
        "Projectile Attack Skills have 50% increased Critical Strike Chance",
        "CritChance",
        ModType::Inc,
        50.0,
    );
    assert_eq!(crit.flags, ModFlags::NONE);
    assert!(matches!(
        crit.tags.as_slice(),
        [ModTag::SkillType { skill_type: 41, .. }]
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
        skill_type: 51,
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
fn ally_redirect_specials_parse_spectre_totem_and_void_spawn_lines() {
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
