//! Whole-line modifiers for evasion, overcapped resistance scaling, gem levels, and effect scaling.

use std::collections::BTreeMap;

use pob_core::mod_db::{
    Mod, ModFlags, ModTag, ModType, ModValue, PerStatTag, PercentStatTag, SocketedInTag,
};

use super::scan::Captures;
use super::spec::skill_type;

type Build = fn(&Captures) -> Vec<Mod>;

fn num(caps: &Captures) -> f64 {
    caps.nums.first().copied().unwrap_or_default()
}

pub(super) fn title(word: &str) -> String {
    let mut chars = word.chars();
    chars
        .next()
        .map_or_default(|c| c.to_uppercase().chain(chars).collect())
}

/// Stat scales with the overcapped resistance (`PerStat` of `<Element>ResistOverCap`).
fn overcap_per_stat(target: &str, mod_type: ModType, value: f64, element: &str) -> Vec<Mod> {
    let tag = PerStatTag {
        stat: format!("{}ResistOverCap", title(element)),
        base: 0.0,
        ..PerStatTag::default()
    };
    vec![Mod::number(target, mod_type, value).with_tag(ModTag::PerStat(tag))]
}

/// `GemProperty` list entry that raises the level or quality of matching gems.
fn gem_property(keyword: &str, key: &str, value: f64) -> Mod {
    let entry = BTreeMap::from([
        ("keyword".to_owned(), ModValue::Text(keyword.to_owned())),
        ("key".to_owned(), ModValue::Text(key.to_owned())),
        ("value".to_owned(), ModValue::Number(value)),
    ]);
    Mod::new("GemProperty", ModType::List, ModValue::ListEntry(entry))
}

fn gem_level_by_keyword(caps: &Captures) -> Vec<Mod> {
    let keyword = caps.texts.first().map_or("all", String::as_str);
    vec![gem_property(keyword, "level", num(caps))]
}

fn abyssal_sockets(caps: &Captures) -> Vec<Mod> {
    vec![Mod::number("AbyssalSocketCount", ModType::Base, num(caps))]
}

fn socketed_gem_property(keyword: &str, key: &str, value: f64) -> Vec<Mod> {
    vec![gem_property(keyword, key, value).with_tag(ModTag::SocketedIn(SocketedInTag::default()))]
}

fn extra_support(caps: &Captures) -> Vec<Mod> {
    let level = num(caps);
    let name = caps.texts.first().map_or("", String::as_str).trim();
    if name.is_empty() {
        return Vec::new();
    }
    let entry = BTreeMap::from([
        ("name".to_owned(), ModValue::Text(name.to_owned())),
        ("level".to_owned(), ModValue::Number(level)),
        // Only the "Skills socketed in ..." wordings set it upstream (`ModParser.lua:3479-3480`).
        (
            "applies_to_granted_skills".to_owned(),
            ModValue::Bool(false),
        ),
    ]);
    vec![
        Mod::new("ExtraSupport", ModType::List, ModValue::ListEntry(entry))
            .with_tag(ModTag::SocketedIn(SocketedInTag::default())),
    ]
}

fn res_convert(caps: &Captures, suffix: &str, value: f64) -> Vec<Mod> {
    let (Some(from), Some(to1), Some(to2)) =
        (caps.texts.first(), caps.texts.get(1), caps.texts.get(2))
    else {
        return Vec::new();
    };
    let from = title(from);
    [to1, to2]
        .into_iter()
        .map(|to| {
            Mod::number(
                &format!("{from}{suffix}{}", title(to)),
                ModType::Base,
                value,
            )
        })
        .collect()
}

fn weapon_es_lightning(caps: &Captures) -> Vec<Mod> {
    let tag = PercentStatTag {
        stat: "EnergyShield".to_owned(),
        percent: Some(num(caps)),
        ..PercentStatTag::default()
    };
    vec![
        Mod::number("LightningMax", ModType::Base, 1.0)
            .with_tag(ModTag::PercentStat(tag))
            .with_tag(ModTag::SkillType {
                skill_type: skill_type::ATTACK,
                neg: false,
            }),
    ]
}

/// `#% of <type> [and <type>] damage [from hits] taken as <type>`: one modifier per source type.
fn taken_as(caps: &Captures) -> Vec<Mod> {
    let name = |from: &str, to: &str| format!("{}DamageTakenAs{}", title(from), title(to));
    caps.texts.split_last().map_or_else(Vec::new, |(to, from)| {
        from.iter()
            .map(|from| Mod::number(&name(from, to), ModType::Base, num(caps)))
            .collect()
    })
}

fn non_chaos_es_bypass(value: f64) -> Vec<Mod> {
    [
        "PhysicalEnergyShieldBypass",
        "LightningEnergyShieldBypass",
        "ColdEnergyShieldBypass",
        "FireEnergyShieldBypass",
    ]
    .into_iter()
    .map(|name| Mod::number(name, ModType::Base, value))
    .collect()
}

fn transcendence(instead_of_phys: bool) -> Vec<Mod> {
    let mut mods = vec![
        Mod::number("ArmourAppliesToFireDamageTaken", ModType::Base, 100.0),
        Mod::number("ArmourAppliesToColdDamageTaken", ModType::Base, 100.0),
        Mod::number("ArmourAppliesToLightningDamageTaken", ModType::Base, 100.0),
    ];
    if instead_of_phys {
        mods.push(Mod::flag("ArmourDoesNotApplyToPhysicalDamageTaken"));
    }
    mods
}

/// Template and builder pairs. A template must match the whole normalized line.
pub(super) static EXTRA: &[(&str, Build)] = &[
    ("debuffs on you expire #% faster", |c| {
        vec![Mod::number(
            "SelfDebuffExpirationRate",
            ModType::Base,
            num(c),
        )]
    }),
    ("debuffs on you expire #% slower", |c| {
        vec![Mod::number(
            "SelfDebuffExpirationRate",
            ModType::Base,
            -num(c),
        )]
    }),
    ("poisons on you expire #% slower", |c| {
        vec![Mod::number(
            "SelfPoisonDebuffExpirationRate",
            ModType::Base,
            -num(c),
        )]
    }),
    ("unaffected by bleeding", |_| {
        vec![Mod::number("SelfBleedEffect", ModType::More, -100.0)]
    }),
    ("unaffected by poison", |_| {
        vec![Mod::number("SelfPoisonEffect", ModType::More, -100.0)]
    }),
    ("recover # life when you block", |c| {
        vec![Mod::number("LifeOnBlock", ModType::Base, num(c))]
    }),
    ("corrupted blood cannot be inflicted on you", |_| {
        vec![Mod::flag("CorruptedBloodImmune")]
    }),
    ("you cannot be hindered", |_| {
        vec![Mod::flag("HinderImmune")]
    }),
    ("immune to hinder", |_| vec![Mod::flag("HinderImmune")]),
    ("you cannot be maimed", |_| vec![Mod::flag("MaimImmune")]),
    ("you cannot be impaled", |_| vec![Mod::flag("ImpaleImmune")]),
    ("cannot be blinded", |_| {
        vec![
            Mod::flag("Condition:CannotBeBlinded"),
            Mod::flag("BlindImmune"),
        ]
    }),
    (
        "gems socketed always have the quality bonus from socket colour",
        |_| vec![Mod::flag("SocketAlwaysMatches")],
    ),
    ("cannot be knocked back", |_| {
        vec![Mod::flag("KnockbackImmune")]
    }),
    ("cannot be shocked", |_| vec![Mod::flag("ShockImmune")]),
    ("immune to shock", |_| vec![Mod::flag("ShockImmune")]),
    ("immunity to shock", |_| vec![Mod::flag("ShockImmune")]),
    ("cannot be frozen", |_| vec![Mod::flag("FreezeImmune")]),
    ("immune to freeze", |_| vec![Mod::flag("FreezeImmune")]),
    ("immunity to freeze", |_| vec![Mod::flag("FreezeImmune")]),
    ("cannot be chilled", |_| vec![Mod::flag("ChillImmune")]),
    ("immune to chill", |_| vec![Mod::flag("ChillImmune")]),
    ("immunity to chill", |_| vec![Mod::flag("ChillImmune")]),
    ("cannot be ignited", |_| vec![Mod::flag("IgniteImmune")]),
    ("immune to ignite", |_| vec![Mod::flag("IgniteImmune")]),
    ("immunity to ignite", |_| vec![Mod::flag("IgniteImmune")]),
    ("immune to ignite and shock", |_| {
        vec![Mod::flag("IgniteImmune"), Mod::flag("ShockImmune")]
    }),
    ("cannot be inflicted with bleeding", |_| {
        vec![Mod::flag("BleedImmune")]
    }),
    ("bleeding cannot be inflicted on you", |_| {
        vec![Mod::flag("BleedImmune")]
    }),
    ("you are immune to bleeding", |_| {
        vec![Mod::flag("BleedImmune")]
    }),
    ("immune to poison", |_| vec![Mod::flag("PoisonImmune")]),
    ("immunity to poison", |_| vec![Mod::flag("PoisonImmune")]),
    ("cannot be poisoned", |_| vec![Mod::flag("PoisonImmune")]),
    ("you are immune to curses", |_| {
        vec![Mod::flag("CurseImmune")]
    }),
    (
        "chance to avoid being shocked applies to all elemental ailments",
        |_| vec![Mod::flag("ShockAvoidAppliesToElementalAilments")],
    ),
    (
        "modifiers to chance to avoid being shocked apply to all elemental ailments",
        |_| vec![Mod::flag("ShockAvoidAppliesToElementalAilments")],
    ),
    ("hits can't be evaded", |_| {
        vec![Mod::flag("CannotBeEvaded")]
    }),
    ("armour is increased by overcapped fire resistance", |_| {
        overcap_per_stat("Armour", ModType::Inc, 1.0, "fire")
    }),
    ("armour is increased by overcapped cold resistance", |_| {
        overcap_per_stat("Armour", ModType::Inc, 1.0, "cold")
    }),
    (
        "armour is increased by overcapped lightning resistance",
        |_| overcap_per_stat("Armour", ModType::Inc, 1.0, "lightning"),
    ),
    (
        "evasion rating is increased by overcapped @ resistance",
        |c| {
            let el = c.texts.first().map_or("", String::as_str);
            overcap_per_stat("Evasion", ModType::Inc, 1.0, el)
        },
    ),
    ("mana is increased by #% of overcapped @ resistance", |c| {
        let el = c.texts.first().map_or("", String::as_str);
        overcap_per_stat("Mana", ModType::Inc, num(c) / 100.0, el)
    }),
    ("#% increased attack damage per # armour", |c| {
        let div = c.nums.get(1).copied().unwrap_or(1.0);
        let tag = PerStatTag {
            stat: "Armour".to_owned(),
            div: Some(div),
            ..PerStatTag::default()
        };
        vec![
            Mod::number("Damage", ModType::Inc, num(c))
                .with_flags(ModFlags::ATTACK)
                .with_tag(ModTag::PerStat(tag)),
        ]
    }),
    (
        "attacks with this weapon have added maximum lightning damage equal to #% of player's maximum energy shield",
        weapon_es_lightning,
    ),
    (
        "attacks with this weapon have added maximum lightning damage equal to #% of your maximum energy shield",
        weapon_es_lightning,
    ),
    (
        "attacks with this weapon have added maximum lightning damage equal to #% of your energy shield",
        weapon_es_lightning,
    ),
    (
        "elemental resistances have maximum equal to highest maximum elemental resistance",
        |_| vec![Mod::flag("ElementalResistMaxIsHighestResistMax")],
    ),
    (
        "your maximum frenzy charges is equal to your maximum power charges",
        |_| vec![Mod::flag("MaximumFrenzyChargesIsMaximumPowerCharges")],
    ),
    (
        "your maximum endurance charges is equal to your maximum frenzy charges",
        |_| vec![Mod::flag("MaximumEnduranceChargesIsMaximumFrenzyCharges")],
    ),
    (
        "modifiers to maximum @ resistance also apply to maximum @ and @ resistances",
        |c| res_convert(c, "MaxResConvertTo", 100.0),
    ),
    (
        "modifiers to @ resistance also apply to @ and @ resistances at #% of their value",
        |c| res_convert(c, "ResConvertTo", num(c)),
    ),
    ("$ to level of all skill gems", |c| {
        vec![gem_property("skill", "level", num(c))]
    }),
    ("$% to quality of all skill gems", |c| {
        vec![gem_property("skill", "quality", num(c))]
    }),
    // Upstream keeps `skill` in the keyword list, which excludes support gems.
    ("$ to level of all * skill gems", |c| {
        let words = c.texts.first().map_or("", String::as_str);
        vec![gem_property(&format!("{words} skill"), "level", num(c))]
    }),
    ("$ to level of all * gems", gem_level_by_keyword),
    ("$ to level of all @ skills", gem_level_by_keyword),
    ("$ to level of socketed gems", |c| {
        socketed_gem_property("all", "level", num(c))
    }),
    ("$ to level of socketed @ gems", |c| {
        let keyword = c.texts.first().map_or("all", String::as_str);
        socketed_gem_property(keyword, "level", num(c))
    }),
    ("$% to quality of socketed gems", |c| {
        socketed_gem_property("all", "quality", num(c))
    }),
    ("$% to quality of socketed @ gems", |c| {
        let keyword = c.texts.first().map_or("all", String::as_str);
        socketed_gem_property(keyword, "quality", num(c))
    }),
    ("socketed gems are supported by level # *", extra_support),
    ("has # abyssal socket", abyssal_sockets),
    ("has # abyssal sockets", abyssal_sockets),
    ("* has #% increased aura effect", |c| {
        let skill = c.texts.first().map_or("", String::as_str).trim();
        if skill.is_empty() {
            return Vec::new();
        }
        vec![Mod::number("AuraEffect", ModType::Inc, num(c)).with_tag(ModTag::skill_name(&[skill]))]
    }),
    (
        "#% increased effect of jewel socket passive skills containing corrupted magic jewels",
        |c| {
            vec![Mod::number(
                "CorruptedMagicJewelEffect",
                ModType::Inc,
                num(c),
            )]
        },
    ),
    (
        "auras from your skills have #% increased effect on you",
        |c| vec![Mod::number("SkillAuraEffectOnSelf", ModType::Inc, num(c))],
    ),
    ("#% increased effect", |c| {
        vec![Mod::number("LocalEffect", ModType::Inc, num(c))]
    }),
    ("#% reduced effect", |c| {
        vec![Mod::number("LocalEffect", ModType::Inc, -num(c))]
    }),
    ("flasks applied to you have #% increased effect", |c| {
        vec![Mod::number("FlaskEffect", ModType::Inc, num(c))]
    }),
    ("#% of @ and @ damage from hits taken as @ damage", taken_as),
    ("#% of @ damage from hits taken as @ damage", taken_as),
    (
        "#% of @ damage from hits taken as @ damage from hits",
        taken_as,
    ),
    ("#% of @ damage taken as @ damage", taken_as),
    ("#% of @ damage taken as @", taken_as),
    (
        "armour applies to fire, cold and lightning damage taken from hits instead of physical damage",
        |_| transcendence(true),
    ),
    (
        "armour applies to fire, cold and lightning damage from hits instead of physical damage",
        |_| transcendence(true),
    ),
    (
        "armour applies to fire, cold and lightning damage taken from hits",
        |_| transcendence(false),
    ),
    (
        "armour applies to fire, cold and lightning damage from hits",
        |_| transcendence(false),
    ),
    (
        "#% of armour also applies to chaos damage taken from hits",
        |c| {
            vec![Mod::number(
                "ArmourAppliesToChaosDamageTaken",
                ModType::Base,
                num(c),
            )]
        },
    ),
    (
        "armour also applies to chaos damage taken from hits",
        |_| {
            vec![Mod::number(
                "ArmourAppliesToChaosDamageTaken",
                ModType::Base,
                100.0,
            )]
        },
    ),
    (
        "armour also applies to lightning damage taken from hits",
        |_| {
            vec![Mod::number(
                "ArmourAppliesToLightningDamageTaken",
                ModType::Base,
                100.0,
            )]
        },
    ),
    (
        "lightning resistance does not affect lightning damage taken",
        |_| vec![Mod::flag("SelfIgnoreLightningResistance")],
    ),
    ("chaos damage does not bypass energy shield", |_| {
        vec![Mod::flag("ChaosNotBypassEnergyShield")]
    }),
    ("chaos damage taken does not bypass energy shield", |_| {
        vec![Mod::flag("ChaosNotBypassEnergyShield")]
    }),
    (
        "#% of chaos damage taken does not bypass energy shield",
        |c| {
            vec![Mod::number(
                "ChaosEnergyShieldBypass",
                ModType::Base,
                -num(c),
            )]
        },
    ),
    ("#% of chaos damage does not bypass energy shield", |c| {
        vec![Mod::number(
            "ChaosEnergyShieldBypass",
            ModType::Base,
            -num(c),
        )]
    }),
    ("#% of non-chaos damage taken bypasses energy shield", |c| {
        non_chaos_es_bypass(num(c))
    }),
    ("physical damage taken bypasses energy shield", |_| {
        vec![Mod::number(
            "PhysicalEnergyShieldBypass",
            ModType::Base,
            100.0,
        )]
    }),
    ("all damage taken bypasses energy shield", |_| {
        [
            "PhysicalEnergyShieldBypass",
            "LightningEnergyShieldBypass",
            "ColdEnergyShieldBypass",
            "FireEnergyShieldBypass",
            "ChaosEnergyShieldBypass",
        ]
        .into_iter()
        .map(|name| Mod::number(name, ModType::Override, 100.0))
        .collect()
    }),
    ("#% of damage taken bypasses ward", |c| {
        vec![Mod::number("WardBypass", ModType::Base, num(c))]
    }),
    ("ward has a #% chance to not break", |c| {
        vec![Mod::number("WardAvoidBreakChance", ModType::Base, num(c))]
    }),
    ("your hits always ignite", |_| {
        vec![Mod::number("EnemyIgniteChance", ModType::Base, 100.0)]
    }),
    ("hits always ignite", |_| {
        vec![Mod::number("EnemyIgniteChance", ModType::Base, 100.0)]
    }),
    ("ignited enemies burn #% faster", |c| {
        vec![Mod::number("IgniteBurnFaster", ModType::Inc, num(c))]
    }),
    ("ignites you inflict deal damage #% faster", |c| {
        vec![Mod::number("IgniteBurnFaster", ModType::Inc, num(c))]
    }),
    ("damaging ailments deal damage #% faster", |c| {
        let v = num(c);
        vec![
            Mod::number("IgniteBurnFaster", ModType::Inc, v),
            Mod::number("BleedFaster", ModType::Inc, v),
            Mod::number("PoisonFaster", ModType::Inc, v),
        ]
    }),
    ("ignore attribute requirements", |_| {
        vec![Mod::flag("IgnoreAttributeRequirements")]
    }),
    ("has no attribute requirements", |_| {
        vec![Mod::flag("NoAttributeRequirements")]
    }),
    (
        "items and gems have #% reduced attribute requirements",
        |c| {
            vec![Mod::number(
                "GlobalAttributeRequirements",
                ModType::Inc,
                -num(c),
            )]
        },
    ),
    (
        "items and gems have #% increased attribute requirements",
        |c| {
            vec![Mod::number(
                "GlobalAttributeRequirements",
                ModType::Inc,
                num(c),
            )]
        },
    ),
];
