//! Whole-line specials for recovery, suppression, and skill cost lines of real `PoE 1` builds.

use pob_core::mod_db::{
    Mod, ModFlags, ModTag, ModType, MultiplierThresholdTag, PerStatTag, PercentStatTag,
    SkillNameTag, StatThresholdTag,
};

use super::pipeline::wrap_aura_mod;
use super::scan::Captures;
use super::spec::skill_type;
use super::special::num;

type Build = fn(&Captures) -> Vec<Mod>;

/// Condition of a shrine buff: `lesser massive` becomes `Condition:LesserMassiveShrine`.
fn shrine_condition(name: &str) -> String {
    let words = name.split_whitespace().map(|word| {
        let mut chars = word.chars();
        chars.next().map_or_else(String::new, |first| {
            first.to_uppercase().chain(chars).collect::<String>()
        })
    });
    format!("Condition:{}Shrine", words.collect::<String>())
}

fn skill_tag(skill_type: u32, neg: bool) -> ModTag {
    ModTag::SkillType { skill_type, neg }
}

fn no_socketed_gems(slot: &str) -> [ModTag; 2] {
    [
        ModTag::MultiplierThreshold(MultiplierThresholdTag {
            var: format!("SocketedGemsIn{slot}"),
            threshold: Some(0.0),
            upper: true,
            ..MultiplierThresholdTag::default()
        }),
        ModTag::condition(&format!("Using{slot}")),
    ]
}

fn slot_number(num: u32) -> ModTag {
    ModTag::SlotNumber { num }
}

fn with_tags(mut m: Mod, tags: impl IntoIterator<Item = ModTag>) -> Vec<Mod> {
    m.tags.extend(tags);
    vec![m]
}

fn percent_of(name: &str, stat: &str, percent: f64) -> Vec<Mod> {
    let tag = ModTag::PercentStat(PercentStatTag {
        stat: stat.to_owned(),
        percent: Some(percent),
        ..PercentStatTag::default()
    });
    vec![Mod::number(name, ModType::Base, 1.0).with_tag(tag)]
}

/// Added chaos damage from a percentage of a stat (`ChaosMin` and `ChaosMax`).
fn added_chaos_of(stat: &str, percent: f64, floor: bool, tags: &[ModTag]) -> Vec<Mod> {
    ["ChaosMin", "ChaosMax"]
        .into_iter()
        .map(|name| {
            let percent_stat = ModTag::PercentStat(PercentStatTag {
                stat: stat.to_owned(),
                percent: Some(percent),
                floor,
                ..PercentStatTag::default()
            });
            let mut m = Mod::number(name, ModType::Base, 1.0).with_tag(percent_stat);
            m.tags.extend(tags.iter().cloned());
            m
        })
        .collect()
}

fn spell_tag() -> ModTag {
    ModTag::SkillType {
        skill_type: skill_type::SPELL,
        neg: false,
    }
}

fn extra_aura(inner: Mod, only_allies: bool) -> Mod {
    wrap_aura_mod(inner, "ExtraAura", only_allies, Vec::new())
}

fn additional_strike_target(c: &Captures) -> Vec<Mod> {
    vec![
        Mod::number("AdditionalStrikeTarget", ModType::Base, num(c))
            .with_tag(ModTag::SkillType {
                skill_type: skill_type::MELEE_SINGLE_TARGET,
                neg: false,
            })
            .with_tag(ModTag::SkillType {
                skill_type: skill_type::VAAL,
                neg: true,
            }),
    ]
}

fn flask_immune(names: &[&str]) -> Vec<Mod> {
    names
        .iter()
        .map(|name| Mod::flag(name).with_tag(ModTag::condition("UsingFlask")))
        .collect()
}

/// Rage gain lines only enable rage (`Condition:CanGainRage`).
fn can_gain_rage(_: &Captures) -> Vec<Mod> {
    vec![Mod::flag("Condition:CanGainRage")]
}

/// Template and builder pairs. A template must match the whole normalized line.
pub(super) static UTILITY_SPECIALS: &[(&str, Build)] = &[
    (
        "you count as on full life while at #% of maximum life or above",
        |c| {
            vec![Mod::number(
                "FullLifePercentage",
                ModType::Base,
                num(c) / 100.0,
            )]
        },
    ),
    (
        "you count as on low life while at #% of maximum life or below",
        |c| {
            vec![Mod::number(
                "LowLifePercentage",
                ModType::Base,
                num(c) / 100.0,
            )]
        },
    ),
    (
        "consecrated ground you create grants #% increased accuracy rating to you and allies",
        |c| {
            vec![extra_aura(
                Mod::number("ConsecratedGroundAlsoAccuracy", ModType::Inc, num(c))
                    .with_tag(ModTag::condition("OnConsecratedGround")),
                false,
            )]
        },
    ),
    (
        "# rage regenerated for every # mana regeneration per second",
        |c| {
            let per_stat = PerStatTag {
                stat: "ManaRegen".to_owned(),
                div: c.nums.get(1).copied(),
                ..PerStatTag::default()
            };
            vec![
                Mod::number("RageRegen", ModType::Base, num(c)).with_tag(ModTag::PerStat(per_stat)),
                Mod::flag("Condition:CanGainRage"),
            ]
        },
    ),
    ("gain # rage when you kill an enemy", can_gain_rage),
    ("gain # rage when you use a warcry", can_gain_rage),
    (
        "you and nearby party members gain # rage when you warcry",
        can_gain_rage,
    ),
    (
        "gain # rage on hit with attacks, no more than once every # seconds",
        can_gain_rage,
    ),
    ("gain # rage on attack hit", can_gain_rage),
    ("gain # rage on hit with axes or swords", can_gain_rage),
    ("gain # rage on melee hit", can_gain_rage),
    ("gain # rage on melee weapon hit", can_gain_rage),
    ("gain # rage on hit with axes", can_gain_rage),
    ("gain # rage when hit by an enemy", can_gain_rage),
    ("gain # rage on hit with retaliation skills", can_gain_rage),
    ("gain # rage when you use a life flask", can_gain_rage),
    (
        "while a unique enemy is in your presence, gain # rage on hit with attacks, no more than once every # seconds",
        can_gain_rage,
    ),
    (
        "while a pinnacle atlas boss is in your presence, gain # rage on hit with attacks, no more than once every # seconds",
        can_gain_rage,
    ),
    ("maximum rage is halved", |_| {
        vec![Mod::number("MaximumRage", ModType::More, -50.0)]
    }),
    ("inherent effects from having rage are tripled", |_| {
        vec![Mod::number("RageEffect", ModType::More, 200.0)]
    }),
    ("prevent $% of suppressed spell damage", |c| {
        vec![Mod::number("SpellSuppressionEffect", ModType::Base, num(c))]
    }),
    ("recover #% of life on kill", |c| {
        percent_of("LifeOnKill", "Life", num(c))
    }),
    ("recover # energy shield when you block spell damage", |c| {
        vec![Mod::number(
            "EnergyShieldOnSpellBlock",
            ModType::Base,
            num(c),
        )]
    }),
    (
        "dexterity provides no inherent bonus to evasion rating",
        |_| vec![Mod::flag("NoDexBonusToEvasion")],
    ),
    ("ignore all movement penalties from armour", |_| {
        vec![Mod::flag("Condition:IgnoreMovementPenalties")]
    }),
    ("non-channelling skills have $ to total mana cost", |c| {
        let tag = ModTag::SkillType {
            skill_type: skill_type::CHANNEL,
            neg: true,
        };
        vec![Mod::number("ManaCost", ModType::Base, num(c)).with_tag(tag)]
    }),
    ("$ to maximum number of eaten souls", |c| {
        vec![Mod::number("SoulEaterMax", ModType::Base, num(c))]
    }),
    ("maximum # eaten souls", |c| {
        vec![Mod::number("SoulEaterMax", ModType::Override, num(c))]
    }),
    ("you have * shrine buff", |c| {
        vec![Mod::flag(&shrine_condition(&c.texts[0]))]
    }),
    ("you have # fortification", |c| {
        vec![Mod::number("MinimumFortification", ModType::Base, num(c))]
    }),
    (
        "if you've attacked recently, you and nearby allies have $% chance to block attack damage",
        |c| {
            with_tags(
                extra_aura(Mod::number("BlockChance", ModType::Base, num(c)), false),
                [ModTag::condition("AttackedRecently")],
            )
        },
    ),
    (
        "if you've cast a spell recently, you and nearby allies have $% chance to block spell damage",
        |c| {
            with_tags(
                extra_aura(
                    Mod::number("SpellBlockChance", ModType::Base, num(c)),
                    false,
                ),
                [ModTag::condition("CastSpellRecently")],
            )
        },
    ),
    (
        "gain #% chance to block from equipped shield instead of the shield's value",
        |c| {
            with_tags(
                Mod::number("ReplaceShieldBlock", ModType::Override, num(c)),
                [ModTag::condition("UsingShield")],
            )
        },
    ),
    (
        "$% chance to block spell damage for each #% overcapped chance to block attack damage",
        |c| {
            let tag = PerStatTag {
                stat: "BlockChanceOverCap".to_owned(),
                div: c.nums.get(1).copied(),
                ..PerStatTag::default()
            };
            with_tags(
                Mod::number("SpellBlockChance", ModType::Base, num(c)),
                [ModTag::PerStat(tag)],
            )
        },
    ),
    (
        "dual wielding does not inherently grant chance to block attack damage",
        |_| vec![Mod::flag("Condition:NoInherentBlock")],
    ),
    (
        "inherent attack speed bonus from dual wielding is doubled while wielding two claws",
        |_| {
            with_tags(
                Mod::flag("Condition:DoubledInherentDualWieldingSpeed"),
                [ModTag::condition("DualWieldingClaws")],
            )
        },
    ),
    ("inherent bonuses from dual wielding are doubled", |_| {
        vec![
            Mod::flag("Condition:DoubledInherentDualWieldingSpeed"),
            Mod::flag("Condition:DoubledInherentDualWieldingBlock"),
        ]
    }),
    ("you and nearby allies have tailwind", |_| {
        vec![extra_aura(Mod::flag("Condition:Tailwind"), false)]
    }),
    (
        "if you've used a skill recently, you and nearby allies have tailwind",
        |_| {
            vec![
                extra_aura(Mod::flag("Condition:Tailwind"), false)
                    .with_tag(ModTag::condition("UsedSkillRecently")),
            ]
        },
    ),
    (
        "consecrated ground you create grants immunity to elemental ailments to you and allies",
        |_| {
            vec![extra_aura(
                Mod::flag("ElementalAilmentImmune")
                    .with_tag(ModTag::condition("OnConsecratedGround")),
                false,
            )]
        },
    ),
    (
        "consecrated ground you create causes life regeneration to also recover energy shield for you and allies",
        |_| {
            vec![extra_aura(
                Mod::flag("LifeRegenerationRecoversEnergyShield")
                    .with_tag(ModTag::condition("OnConsecratedGround")),
                false,
            )]
        },
    ),
    ("nearby allies have culling strike", |_| {
        vec![extra_aura(
            Mod::number("CullPercent", ModType::Max, 10.0),
            true,
        )]
    }),
    ("your critical strike chance is lucky", |_| {
        vec![Mod::flag("CritChanceLucky")]
    }),
    (
        "your lucky or unlucky effects are instead unexciting",
        |_| vec![Mod::flag("Unexciting")],
    ),
    (
        "your lucky or unlucky effects use the best or worst from three rolls instead of two",
        |_| vec![Mod::flag("ExtremeLuck")],
    ),
    (
        "your travel skills critically strike once every 3 uses",
        |_| vec![Mod::flag("Every3UseCrit").with_tag(skill_tag(skill_type::TRAVEL, false))],
    ),
    (
        "every sixth time you cast each spell, all hits are critically strikes these effects do not apply to reservation, duration or channelling spells",
        |_| {
            let excluded = [
                skill_type::HAS_RESERVATION,
                skill_type::DURATION,
                skill_type::CHANNEL,
            ];
            vec![excluded.into_iter().fold(
                Mod::flag("Every6UseCrit").with_tag(skill_tag(skill_type::SPELL, false)),
                |m, kind| m.with_tag(skill_tag(kind, true)),
            )]
        },
    ),
    ("spell critical strike chance bifurcates", |_| {
        vec![Mod::flag("BifurcateCrit").with_flags(ModFlags::SPELL)]
    }),
    ("nearby allies' damage with hits is lucky", |_| {
        vec![extra_aura(Mod::flag("LuckyHits"), true)]
    }),
    (
        "nearby allies' action speed cannot be modified to below base value",
        |_| {
            vec![extra_aura(
                Mod::number("MinimumActionSpeed", ModType::Max, 100.0).with_tag(ModTag::Unscalable),
                true,
            )]
        },
    ),
    (
        "enemies inflict elemental ailments on you instead of nearby allies",
        |_| vec![extra_aura(Mod::flag("ElementalAilmentImmune"), true)],
    ),
    (
        "take no extra damage from critical strikes if you have equipped gloves with no socketed gems",
        |_| {
            with_tags(
                Mod::number("ReduceCritExtraDamage", ModType::Base, 100.0).with_tag(
                    ModTag::GlobalEffect {
                        effect_type: "Global".to_owned(),
                        effect_name: String::new(),
                    },
                ),
                no_socketed_gems("Gloves"),
            )
        },
    ),
    (
        "action speed cannot be modified to below base value if you have equipped boots with no socketed gems",
        |_| {
            with_tags(
                Mod::number("MinimumActionSpeed", ModType::Max, 100.0).with_tag(ModTag::Unscalable),
                no_socketed_gems("Boots"),
            )
        },
    ),
    ("cannot block attack damage", |_| {
        vec![Mod::flag("CannotBlockAttacks")]
    }),
    (
        "cannot be stunned if you have an equipped helmet with no socketed gems",
        |_| with_tags(Mod::flag("StunImmune"), no_socketed_gems("Helmet")),
    ),
    (
        "elemental ailments cannot be inflicted on you if you have an equipped body armour with no socketed gems",
        |_| {
            with_tags(
                Mod::flag("ElementalAilmentImmune"),
                no_socketed_gems("Body Armour"),
            )
        },
    ),
    (
        "non-vaal strike skills target # additional nearby enemies",
        additional_strike_target,
    ),
    (
        "non-vaal strike skills target # additional nearby enemy",
        additional_strike_target,
    ),
    ("immunity to freeze and chill during effect", |_| {
        flask_immune(&["FreezeImmune", "ChillImmune"])
    }),
    ("immunity to freeze and chill during flask effect", |_| {
        flask_immune(&["FreezeImmune", "ChillImmune"])
    }),
    ("immunity to shock during effect", |_| {
        flask_immune(&["ShockImmune"])
    }),
    ("immunity to poison during effect", |_| {
        flask_immune(&["PoisonImmune"])
    }),
    ("immunity to ignite during effect", |_| {
        flask_immune(&["IgniteImmune"])
    }),
    ("immunity to bleeding during effect", |_| {
        flask_immune(&["BleedImmune"])
    }),
    ("immunity to curses during effect", |_| {
        flask_immune(&["CurseImmune"])
    }),
    ("you cannot be cursed with silence", |_| {
        vec![Mod::flag("SilenceImmune")]
    }),
    (
        "left ring slot: your chilling skitterbot's aura applies socketed hex curse instead",
        |_| with_tags(Mod::flag("SkitterbotsCannotChill"), [slot_number(1)]),
    ),
    (
        "left ring slot: your chilling skitterbot's aura applies socketed curse instead",
        |_| with_tags(Mod::flag("SkitterbotsCannotChill"), [slot_number(1)]),
    ),
    (
        "right ring slot: your shocking skitterbot's aura applies socketed hex curse instead",
        |_| with_tags(Mod::flag("SkitterbotsCannotShock"), [slot_number(2)]),
    ),
    (
        "right ring slot: your shocking skitterbot's aura applies socketed curse instead",
        |_| with_tags(Mod::flag("SkitterbotsCannotShock"), [slot_number(2)]),
    ),
    (
        "summon skitterbots also summons a scorching skitterbot",
        |_| vec![Mod::flag("ScorchingSkitterbot")],
    ),
    (
        "summoned skitterbots' auras affect you as well as enemies",
        |_| vec![Mod::flag("SkitterbotAffectPlayer")],
    ),
    (
        "#% increased effect of non-damaging ailments inflicted by summoned skitterbots",
        |c| vec![Mod::number("SkitterbotAilmentEffect", ModType::Inc, num(c))],
    ),
    ("spells cost +#% of life", |c| {
        let tag = PercentStatTag {
            stat: "Life".to_owned(),
            percent: Some(num(c)),
            floor: true,
            ..PercentStatTag::default()
        };
        with_tags(
            Mod::number("LifeCostBase", ModType::Base, 1.0),
            [ModTag::PercentStat(tag), spell_tag()],
        )
    }),
    (
        "spells deal added chaos damage equal to #% of your maximum life",
        |c| added_chaos_of("Life", num(c), false, &[spell_tag()]),
    ),
    (
        "skills gain added chaos damage equal to #% of life cost, if life cost is not higher than the maximum you could spend",
        |c| {
            let threshold = ModTag::StatThreshold(StatThresholdTag {
                // `LifeUnreserved - LifeCost`, set by the skill pass (`StatThreshold` has no
                // `thresholdStat`).
                stat: "LifeUnreservedAfterCost".to_owned(),
                threshold: 0.0,
                upper: false,
            });
            added_chaos_of("LifeCost", num(c), true, &[threshold])
        },
    ),
    (
        "brand recall has #% increased cooldown recovery rate",
        |c| {
            let skill_name = ModTag::SkillName(SkillNameTag {
                skill_names: vec!["Brand Recall".to_owned()],
                ..SkillNameTag::default()
            });
            with_tags(
                Mod::number("CooldownRecovery", ModType::Inc, num(c)),
                [skill_name],
            )
        },
    ),
];
