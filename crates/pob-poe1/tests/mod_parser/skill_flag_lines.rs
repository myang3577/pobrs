//! Lines that set skill, offering, and attribute flags.

use pob_core::mod_db::{ModFlags, ModTag, ModType, ModValue};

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
    ] {
        assert_eq!(single(line).name, flag, "{line}");
    }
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
