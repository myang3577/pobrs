//! Whole-line specials for damaging ailment stacking, base duration, fire-only damage, and hit and
//! ailment damage.

use pob_core::mod_db::{
    KeywordFlags, Mod, ModFlags, ModTag, ModType, MultiplierTag, PerStatTag, StatThresholdTag,
};

use super::super::{
    pipeline::wrap_aura_mod,
    scan::Captures,
    spec::skill_type,
    special::{Build, deals_only, num},
};

fn title_word(word: &str) -> String {
    let mut chars = word.chars();
    chars.next().map_or_else(String::new, |first| {
        first.to_uppercase().chain(chars).collect()
    })
}

fn additional_ignite(_: &Captures) -> Vec<Mod> {
    vec![
        Mod::flag("IgniteCanStack"),
        Mod::number("IgniteStacks", ModType::Base, 1.0),
    ]
}

/// Flask lines that grant immunity during the flask effect.
fn flask_immune(kinds: &[&str]) -> Vec<Mod> {
    kinds
        .iter()
        .map(|kind| Mod::flag(&format!("{kind}Immune")).with_tag(ModTag::condition("UsingFlask")))
        .collect()
}

/// Base duration of an ailment with a fixed base duration (`ModParser.lua:3785`).
fn base_ailment_duration(c: &Captures) -> Vec<Mod> {
    let name = match c.texts.first().map(String::as_str) {
        Some("bleeding" | "bleed") => "BleedDurationBase",
        Some("ignite") => "IgniteDurationBase",
        Some("poison") => "PoisonDurationBase",
        _ => return Vec::new(),
    };
    vec![Mod::number(name, ModType::Override, num(c))]
}

/// Physical, lightning, cold, and chaos damage can ignite (`ModParser.lua:2849-2860`).
fn all_damage_can_ignite(_: &Captures) -> Vec<Mod> {
    ["Physical", "Cold", "Lightning", "Chaos"]
        .iter()
        .map(|kind| Mod::flag(&format!("{kind}CanIgnite")))
        .collect()
}

/// `Inflict <element> Exposure on Hit, applying -#% to <element> Resistance`: the enemy gets the
/// lowest exposure it has (`ModParser.lua:4392`).
fn inflict_exposure(c: &Captures) -> Vec<Mod> {
    let title = |word: Option<&String>| title_word(word.map_or("", String::as_str));
    let effective = || ModTag::condition("Effective");
    vec![
        Mod::number(
            &format!("{}ExposureChance", title(c.texts.first())),
            ModType::Base,
            100.0,
        )
        .with_tag(effective()),
        wrap_aura_mod(
            Mod::number(
                &format!("{}Exposure", title(c.texts.get(1))),
                ModType::Base,
                -num(c),
            ),
            "EnemyModifier",
            false,
            vec![effective()],
        ),
    ]
}

/// `Exposure you inflict applies an extra #% to the affected Resistance` (`ModParser.lua:2719`).
fn extra_exposure(c: &Captures) -> Vec<Mod> {
    vec![Mod::number("ExtraExposure", ModType::Base, -num(c))]
}

/// `<Element> Exposure you inflict applies an extra #% to <Element> Resistance`
/// (`ModParser.lua:4408-4410`).
fn extra_element_exposure(c: &Captures) -> Vec<Mod> {
    let title = title_word(c.texts.first().map_or("", String::as_str));
    vec![Mod::number(
        &format!("Extra{title}Exposure"),
        ModType::Base,
        -num(c),
    )]
}

/// `Exposure you inflict applies at least -#% to the affected Resistance` (`ModParser.lua:4411`).
fn minimum_exposure(c: &Captures) -> Vec<Mod> {
    vec![Mod::number("ExposureMin", ModType::Override, -num(c))]
}

/// The enemy is blinded while the player has hit recently.
fn blind_enemies_on_hit(_: &Captures) -> Vec<Mod> {
    vec![wrap_aura_mod(
        Mod::flag("Condition:Blinded"),
        "EnemyModifier",
        false,
        vec![ModTag::condition("HitRecently")],
    )]
}

fn blinded_nearby_enemies(_: &Captures) -> Vec<Mod> {
    vec![wrap_aura_mod(
        Mod::flag("Condition:Blinded"),
        "EnemyModifier",
        false,
        Vec::new(),
    )]
}

fn scorched_nearby_enemies(_: &Captures) -> Vec<Mod> {
    vec![
        wrap_aura_mod(
            Mod::flag("Condition:Scorched"),
            "EnemyModifier",
            false,
            Vec::new(),
        ),
        Mod::number("ScorchBase", ModType::Base, 10.0),
    ]
}

/// Blind effect applies to the enemy that is blinded (`ModParser.lua:2278`).
fn blind_effect(c: &Captures) -> Vec<Mod> {
    vec![wrap_aura_mod(
        Mod::number("BlindEffect", ModType::Inc, num(c)),
        "EnemyModifier",
        false,
        Vec::new(),
    )]
}

/// Removes the effect of an ailment on the player (`ModParser.lua:5085-5099`).
fn unaffected(ailment: &str, tags: Vec<ModTag>) -> Vec<Mod> {
    let mut effect = Mod::number(&format!("Self{ailment}Effect"), ModType::More, -100.0);
    for tag in tags {
        effect = effect.with_tag(tag);
    }
    vec![effect]
}

fn unaffected_by_ignite_or_shock(c: &Captures) -> Vec<Mod> {
    let within = ModTag::StatThreshold(StatThresholdTag {
        stat: "MaximumLifeManaDifference".to_owned(),
        threshold: num(c),
        upper: true,
        threshold_stat: None,
    });
    ["Ignite", "Shock"]
        .into_iter()
        .flat_map(|ailment| unaffected(ailment, vec![within.clone()]))
        .collect()
}

/// Certain chance to inflict a non-damaging ailment, optionally while affected by an aura
/// (`ModParser.lua:3841, 3910-3912`).
fn always_inflict(ailment: &str, aura: Option<&str>) -> Vec<Mod> {
    let mut m = Mod::number(&format!("Enemy{ailment}Chance"), ModType::Base, 100.0);
    if let Some(aura) = aura {
        m = m.with_tag(ModTag::condition(&format!("AffectedBy{aura}")));
    }
    vec![m]
}

/// `Attacks with this Weapon deal Double Damage` (`ModParser.lua:3210, 3224`).
fn weapon_double_damage(chilled_enemy: bool) -> Vec<Mod> {
    let mut m = Mod::number("DoubleDamageChance", ModType::Base, 100.0)
        .with_flags(ModFlags::HIT)
        .with_tag(ModTag::condition("{Hand}Attack"))
        .with_tag(ModTag::SkillType {
            skill_type: skill_type::ATTACK,
            neg: false,
        });
    if chilled_enemy {
        m = m.with_tag(ModTag::ActorCondition {
            actor: Some("enemy".to_owned()),
            var: Some("Chilled".to_owned()),
            neg: false,
        });
    }
    vec![m]
}

/// `Your <Element> Damage can/cannot <Ailment>` (`ModParser.lua:3706-3711`).
fn damage_can_ailment(c: &Captures, verb: &str) -> Vec<Mod> {
    let (Some(element), Some(ailment)) = (c.texts.first(), c.texts.get(1)) else {
        return Vec::new();
    };
    vec![Mod::flag(&format!(
        "{}{verb}{}",
        title_word(element),
        title_word(ailment)
    ))]
}

/// War of Attrition: more damage per second (or per `div` seconds) that a rare or unique enemy
/// has been in your presence (`ModParser.lua:2904-2909`).
fn presence_damage(num: f64, div: Option<f64>, limit: f64) -> Vec<Mod> {
    vec![
        Mod::number("Damage", ModType::More, num)
            .with_keyword_flags(KeywordFlags::HIT | KeywordFlags::AILMENT)
            .with_tag(ModTag::Multiplier(MultiplierTag {
                var: "EnemyPresenceSeconds".to_owned(),
                actor: Some("enemy".to_owned()),
                div,
                limit: Some(limit),
                ..MultiplierTag::default()
            }))
            .with_tag(ModTag::ActorCondition {
                actor: Some("enemy".to_owned()),
                var: Some("RareOrUnique".to_owned()),
                neg: false,
            }),
    ]
}

/// Follow-Through (`ModParser.lua:2690-2695`).
fn follow_through(c: &Captures) -> Vec<Mod> {
    let mut m = Mod::number("Damage", ModType::Inc, num(c))
        .with_keyword_flags(KeywordFlags::HIT | KeywordFlags::AILMENT)
        .with_tag(ModTag::PerStat(PerStatTag {
            stat: "ChainRemaining".to_owned(),
            ..PerStatTag::default()
        }))
        .with_tag(ModTag::SkillType {
            skill_type: skill_type::PROJECTILE,
            neg: false,
        });
    if let Some(&limit) = c.nums.get(1) {
        m = m.with_tag(ModTag::GlobalLimit {
            limit,
            key: "FollowThrough".to_owned(),
        });
    }
    vec![m]
}

/// Master Toxicist (`ModParser.lua:3014`).
fn poison_chance_more_during_flask(c: &Captures) -> Vec<Mod> {
    let chance = num(c);
    let more = c.nums.get(1).copied().unwrap_or(0.0);
    vec![
        Mod::number("Damage", ModType::More, more * chance / 100.0)
            .with_keyword_flags(KeywordFlags::POISON)
            .with_tag(ModTag::condition("UsingFlask")),
    ]
}

pub(in crate::mod_parser) const AILMENT_SPECIALS: &[(&str, Build)] = &[
    (
        "deal #% more damage with hits and ailments to rare and unique enemies for each second they've ever been in your presence, up to a maximum of #%",
        |c| presence_damage(num(c), None, c.nums.get(1).copied().unwrap_or_default()),
    ),
    (
        "deal #% more damage with hits and ailments to rare and unique enemies for every # seconds they've ever been in your presence, up to a maximum of #%",
        |c| {
            let nums = &c.nums;
            presence_damage(
                num(c),
                nums.get(1).copied(),
                nums.get(2).copied().unwrap_or_default(),
            )
        },
    ),
    (
        "projectiles deal #% increased damage with hits and ailments for each remaining chain, up to a maximum of #%",
        follow_through,
    ),
    (
        "projectiles deal #% increased damage with hits and ailments for each remaining chain, up to #%",
        follow_through,
    ),
    (
        "poisons you inflict during any flask effect have #% chance to deal #% more damage",
        poison_chance_more_during_flask,
    ),
    (
        "#% chance to inflict an additional poison on the same target when you inflict poison",
        |c| vec![Mod::number("AdditionalPoisonChance", ModType::Base, num(c))],
    ),
    (
        "minions have #% chance to deal double damage while they are on full life",
        |c| {
            let inner = Mod::number("DoubleDamageChance", ModType::Base, num(c))
                .with_tag(ModTag::condition("FullLife"));
            vec![wrap_aura_mod(inner, "MinionModifier", false, Vec::new())]
        },
    ),
    (
        "minions have a #% chance to impale on hit with attacks",
        |c| {
            let inner = Mod::number("ImpaleChance", ModType::Base, num(c));
            vec![wrap_aura_mod(inner, "MinionModifier", false, Vec::new())]
        },
    ),
    ("attacks with this weapon deal double damage", |_| {
        weapon_double_damage(false)
    }),
    (
        "attacks with this weapon deal double damage to chilled enemies",
        |_| weapon_double_damage(true),
    ),
    ("your elemental damage can shock", |_| {
        vec![Mod::flag("ColdCanShock"), Mod::flag("FireCanShock")]
    }),
    ("your @ damage can @", |c| damage_can_ailment(c, "Can")),
    ("your @ damage cannot @", |c| {
        damage_can_ailment(c, "Cannot")
    }),
    ("scorch enemies in close range when you block", |_| {
        always_inflict("Scorch", None)
    }),
    ("always scorch while affected by anger", |_| {
        always_inflict("Scorch", Some("Anger"))
    }),
    ("always inflict brittle while affected by hatred", |_| {
        always_inflict("Brittle", Some("Hatred"))
    }),
    ("always sap while affected by wrath", |_| {
        always_inflict("Sap", Some("Wrath"))
    }),
    (
        "enemies ignited or chilled by you have -#% to elemental resistances",
        |c| {
            let inner = Mod::number("ElementalResist", ModType::Base, -num(c)).with_tag(
                ModTag::ConditionList {
                    var_list: vec!["Ignited".to_owned(), "Chilled".to_owned()],
                    neg: false,
                },
            );
            vec![wrap_aura_mod(inner, "EnemyModifier", false, Vec::new())]
        },
    ),
    (
        "modifiers to chance to suppress spell damage also apply to chance to avoid elemental ailments at #% of their value",
        |c| {
            vec![
                Mod::number(
                    "SpellSuppressionAppliesToAilmentAvoidancePercent",
                    ModType::Base,
                    num(c),
                ),
                Mod::flag("SpellSuppressionAppliesToAilmentAvoidance"),
            ]
        },
    ),
    (
        "you can inflict an additional ignite on an enemy",
        additional_ignite,
    ),
    (
        "you can inflict an additional ignite on each enemy",
        additional_ignite,
    ),
    ("base @ duration is # second", base_ailment_duration),
    ("base @ duration is # seconds", base_ailment_duration),
    ("cannot deal non-@ damage", deals_only),
    ("you can apply an additional curse", |_| {
        vec![Mod::number("EnemyCurseLimit", ModType::Base, 1.0)]
    }),
    (
        "inflict @ exposure on hit, applying -#% to @ resistance",
        inflict_exposure,
    ),
    (
        "exposure you inflict applies an extra -#% to the affected resistance",
        extra_exposure,
    ),
    (
        "@ exposure you inflict applies an extra -#% to @ resistance",
        extra_element_exposure,
    ),
    (
        "exposure you inflict applies at least -#% to the affected resistance",
        minimum_exposure,
    ),
    ("all damage can ignite", all_damage_can_ignite),
    ("all damage with hits can ignite", all_damage_can_ignite),
    ("blind enemies on hit", blind_enemies_on_hit),
    ("$% to maximum effect of shock", |c| {
        vec![Mod::number("ShockMax", ModType::Base, num(c))]
    }),
    ("#% increased blind effect", blind_effect),
    (
        "#% increased effect of blind from melee weapons",
        blind_effect,
    ),
    ("nearby enemies are blinded", blinded_nearby_enemies),
    ("nearby enemies are scorched", scorched_nearby_enemies),
    ("unaffected by ignite", |_| unaffected("Ignite", Vec::new())),
    (
        "unaffected by ignite or shock if maximum life and maximum mana are within #",
        unaffected_by_ignite_or_shock,
    ),
    ("unaffected by chill", |_| unaffected("Chill", Vec::new())),
    ("unaffected by chill while leeching mana", |_| {
        unaffected("Chill", vec![ModTag::condition("LeechingMana")])
    }),
    ("unaffected by chill while channelling", |_| {
        unaffected("Chill", vec![ModTag::condition("Channelling")])
    }),
    ("unaffected by freeze", |_| unaffected("Freeze", Vec::new())),
    ("unaffected by shock", |_| unaffected("Shock", Vec::new())),
    ("unaffected by shock while leeching energy shield", |_| {
        unaffected("Shock", vec![ModTag::condition("LeechingEnergyShield")])
    }),
    ("unaffected by shock while channelling", |_| {
        unaffected("Shock", vec![ModTag::condition("Channelling")])
    }),
    ("unaffected by scorch", |_| unaffected("Scorch", Vec::new())),
    ("unaffected by brittle", |_| {
        unaffected("Brittle", Vec::new())
    }),
    ("unaffected by sap", |_| unaffected("Sap", Vec::new())),
    ("immunity to freeze and chill during effect", |_| {
        flask_immune(&["Freeze", "Chill"])
    }),
    ("immunity to freeze and chill during flask effect", |_| {
        flask_immune(&["Freeze", "Chill"])
    }),
    ("immunity to shock during effect", |_| {
        flask_immune(&["Shock"])
    }),
    ("immunity to poison during effect", |_| {
        flask_immune(&["Poison"])
    }),
    ("immunity to ignite during effect", |_| {
        flask_immune(&["Ignite"])
    }),
    ("immunity to bleeding during effect", |_| {
        flask_immune(&["Bleed"])
    }),
    (
        "immunity to bleeding and corrupted blood during effect",
        |_| flask_immune(&["Bleed", "CorruptedBlood"]),
    ),
    (
        "immunity to bleeding and corrupted blood during flask effect",
        |_| flask_immune(&["Bleed", "CorruptedBlood"]),
    ),
    ("immunity to curses during effect", |_| {
        flask_immune(&["Curse"])
    }),
    (
        "#% increased elemental damage with hits and ailments for each type of elemental ailment on enemy",
        |c| {
            [
                "Frozen", "Chilled", "Ignited", "Shocked", "Scorched", "Brittle", "Sapped",
            ]
            .into_iter()
            .map(|ailment| {
                Mod::number("ElementalDamage", ModType::Inc, num(c))
                    .with_keyword_flags(KeywordFlags::HIT | KeywordFlags::AILMENT)
                    .with_tag(ModTag::ActorCondition {
                        actor: Some("enemy".to_owned()),
                        var: Some(ailment.to_owned()),
                        neg: false,
                    })
            })
            .collect()
        },
    ),
    (
        "every second, inflict withered on nearby enemies for # seconds",
        |_| vec![Mod::flag("Condition:CanWither")],
    ),
    (
        "all damage from critical strikes can apply lightning ailments during effect",
        |_| {
            ["Physical", "Cold", "Fire", "Chaos"]
                .into_iter()
                .flat_map(|kind| {
                    ["Shock", "Sap"].into_iter().map(move |ailment| {
                        Mod::flag(&format!("{kind}Can{ailment}"))
                            .with_tag(ModTag::condition("UsingFlask"))
                            .with_tag(ModTag::not_condition("NeverCrit"))
                    })
                })
                .collect()
        },
    ),
];
