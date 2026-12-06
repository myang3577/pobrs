//! Additional modifier names and whole-line special templates needed by real `PoE 1` builds.

use std::collections::BTreeMap;

use pob_core::mod_db::{
    Mod, ModFlags, ModTag, ModType, ModValue, MultiplierTag, PerStatTag, StatThresholdTag,
};

use super::extra::title;
use super::scan::Captures;
use super::spec::{NameEntry as N, TagSpec, skill_type};
use super::special::num;
use super::tables::damage_type;

type Build = fn(&Captures) -> Vec<Mod>;

fn offerings_affect_player(skills: &[&str]) -> Vec<Mod> {
    let inner = Mod::new(
        "SkillData",
        ModType::List,
        ModValue::ListEntry(BTreeMap::from([
            ("key".to_owned(), ModValue::Text("buffNotPlayer".to_owned())),
            ("value".to_owned(), ModValue::Bool(false)),
        ])),
    );
    let Ok(encoded) = serde_json::to_string(&inner) else {
        return Vec::new();
    };
    let entry = BTreeMap::from([("mod".to_owned(), ModValue::Text(encoded))]);
    vec![
        Mod::new("ExtraSkillMod", ModType::List, ModValue::ListEntry(entry))
            .with_tag(ModTag::skill_name(skills)),
    ]
}

fn per_stat_mod(name: &str, mod_type: ModType, value: f64, stat: &str, div: f64) -> Mod {
    Mod::number(name, mod_type, value).with_tag(ModTag::PerStat(PerStatTag {
        stat: stat.to_owned(),
        div: Some(div),
        ..PerStatTag::default()
    }))
}

fn journey_tattoo(name: &str, mult_var: &str, value: f64) -> Vec<Mod> {
    vec![
        Mod::number(name, ModType::Base, value).with_tag(ModTag::multiplier(mult_var)),
        Mod::number(&format!("Multiplier:{mult_var}"), ModType::Base, 1.0),
    ]
}

fn crit_extra_reduction(value: f64, extra_tag: Option<ModTag>) -> Vec<Mod> {
    let mut m = Mod::number("ReduceCritExtraDamage", ModType::Base, value);
    if let Some(tag) = extra_tag {
        m = m.with_tag(tag);
    }
    vec![m]
}

fn armour_es_matching_slots(value: f64) -> Vec<Mod> {
    let mut m = Mod::number("Body ArmourESAndArmour", ModType::Inc, value);
    for slot in ["Gloves", "Helmet", "Boots"] {
        for stat in ["ArmourOn", "EnergyShieldOn"] {
            m = m.with_tag(ModTag::StatThreshold(StatThresholdTag {
                stat: format!("{stat}{slot}"),
                threshold: 1.0,
                upper: false,
                threshold_stat: None,
            }));
        }
    }
    vec![m]
}

fn precise_technique(value: f64) -> Vec<Mod> {
    vec![
        Mod::flag("PreciseTechnique"),
        Mod::number("Damage", ModType::More, value)
            .with_flags(ModFlags::ATTACK)
            .with_tag(ModTag::condition("MainHandAccRatingHigherThanMaxLife"))
            .with_tag(ModTag::condition("MainHandAttack")),
        Mod::number("Damage", ModType::More, value)
            .with_flags(ModFlags::ATTACK)
            .with_tag(ModTag::condition("OffHandAccRatingHigherThanMaxLife"))
            .with_tag(ModTag::condition("OffHandAttack")),
    ]
}

fn quality_scaled(name: &str, mod_type: ModType, caps: &Captures) -> Vec<Mod> {
    let div = caps.nums.get(1).copied().unwrap_or(1.0).max(1.0);
    let m = Mod::number(name, mod_type, num(caps)).with_tag(ModTag::Multiplier(MultiplierTag {
        var: "QualityOn{SlotName}".to_owned(),
        div: Some(div),
        ..MultiplierTag::default()
    }));
    vec![m]
}

fn jewel_data(key: &str, value: f64) -> Vec<Mod> {
    let entry = BTreeMap::from([
        ("key".to_owned(), ModValue::Text(key.to_owned())),
        ("value".to_owned(), ModValue::Number(value)),
    ]);
    vec![Mod::new(
        "JewelData",
        ModType::List,
        ModValue::ListEntry(entry),
    )]
}

fn purposeful_harbinger(num_val: f64, limit: Option<f64>) -> Vec<Mod> {
    let tag = ModTag::Multiplier(MultiplierTag {
        var: "Herald".to_owned(),
        limit,
        limit_total: limit.is_some(),
        ..MultiplierTag::default()
    });
    vec![Mod::number("SkillAuraEffectOnSelf", ModType::Inc, num_val).with_tag(tag)]
}

/// Additional `modNameList` phrases used by real `PoE 1` builds.
pub(super) static REAL_NAMES: &[N] = &[
    N::new("damage over time taken", &["DamageTakenOverTime"]),
    N::new(
        "damage taken from damage over time",
        &["DamageTakenOverTime"],
    ),
    N::new(
        "physical damage over time taken",
        &["PhysicalDamageTakenOverTime"],
    ),
    N::new(
        "chaos damage over time taken",
        &["ChaosDamageTakenOverTime"],
    ),
    N::new("total cost", &["Cost"]),
    N::new("cost of", &["Cost"]),
    N::new("cost of skills", &["Cost"]),
    N::new("cost of attacks", &["Cost"]).tags(&[TagSpec::Skill(skill_type::ATTACK)]),
    N::new("rage cost of skills", &["RageCost"]),
    N::new("cost efficiency", &["CostEfficiency"]),
    N::new("cost efficiency of skills", &["CostEfficiency"]),
    N::new("cost efficiency of attacks", &["CostEfficiency"])
        .tags(&[TagSpec::Skill(skill_type::ATTACK)]),
    N::new("cost efficiency of spells", &["CostEfficiency"])
        .tags(&[TagSpec::Skill(skill_type::SPELL)]),
    N::new("mana cost efficiency", &["ManaCostEfficiency"]),
    N::new("mana cost efficiency of skills", &["ManaCostEfficiency"]),
    N::new("mana cost efficiency of attacks", &["ManaCostEfficiency"])
        .tags(&[TagSpec::Skill(skill_type::ATTACK)]),
    N::new("mana cost efficiency of spells", &["ManaCostEfficiency"])
        .tags(&[TagSpec::Skill(skill_type::SPELL)]),
    N::new("life cost efficiency", &["LifeCostEfficiency"]),
    N::new("life cost efficiency of skills", &["LifeCostEfficiency"]),
    N::new("energy shield cost efficiency", &["ESCostEfficiency"]),
    N::new(
        "energy shield cost efficiency of skills",
        &["ESCostEfficiency"],
    ),
    N::new("es cost efficiency", &["ESCostEfficiency"]),
    N::new("es cost efficiency of skills", &["ESCostEfficiency"]),
    N::new("power charge duration", &["PowerChargesDuration"]),
    N::new("frenzy charge duration", &["FrenzyChargesDuration"]),
    N::new("endurance charge duration", &["EnduranceChargesDuration"]),
    N::new(
        "endurance, frenzy and power charge duration",
        &[
            "PowerChargesDuration",
            "FrenzyChargesDuration",
            "EnduranceChargesDuration",
        ],
    ),
    N::new("charge duration", &["ChargeDuration"]),
    N::new(
        "life and mana leech is instant",
        &["InstantManaLeech", "InstantLifeLeech"],
    ),
    N::new("life leech is instant", &["InstantLifeLeech"]),
    N::new("mana leech is instant", &["InstantManaLeech"]),
    N::new(
        "energy shield leech is instant",
        &["InstantEnergyShieldLeech"],
    ),
    N::new(
        "leech is instant",
        &[
            "InstantEnergyShieldLeech",
            "InstantManaLeech",
            "InstantLifeLeech",
        ],
    ),
    N::new("minimum physical damage", &["MinPhysicalDamage"]),
    N::new("maximum physical damage", &["MaxPhysicalDamage"]),
    N::new("minimum lightning damage", &["MinLightningDamage"]),
    N::new("maximum lightning damage", &["MaxLightningDamage"]),
    N::new("minimum cold damage", &["MinColdDamage"]),
    N::new("maximum cold damage", &["MaxColdDamage"]),
    N::new("minimum fire damage", &["MinFireDamage"]),
    N::new("maximum fire damage", &["MaxFireDamage"]),
    N::new("minimum chaos damage", &["MinChaosDamage"]),
    N::new("maximum chaos damage", &["MaxChaosDamage"]),
    N::new("non-chaos damage", &["NonChaosDamage"]),
    N::new("action speed", &["ActionSpeed"]),
    N::new("stun recovery", &["StunRecovery"]),
    N::new("stun and block recovery", &["StunRecovery"]),
    N::new("block and stun recovery", &["StunRecovery"]),
    N::new("stun duration on you", &["StunDuration"]),
    N::new("stun threshold", &["StunThreshold"]),
    N::new("block recovery", &["BlockRecovery"]),
    N::new("enemy stun threshold", &["EnemyStunThreshold"]),
    N::new("stun duration on enemies", &["EnemyStunDuration"]),
    N::new("stun duration", &["EnemyStunDuration"]),
    N::new("mine throwing speed", &["MineLayingSpeed"]),
    N::new(
        "trap and mine throwing speed",
        &["TrapThrowingSpeed", "MineLayingSpeed"],
    ),
    N::new("flask effect duration", &["FlaskDuration"]),
    N::new("life recovery from flasks used", &["FlaskLifeRecovery"]),
    N::new("life recovery from flasks", &["FlaskLifeRecovery"]),
    N::new("mana recovery from flasks", &["FlaskManaRecovery"]),
    N::new(
        "life and mana recovery from flasks",
        &["FlaskLifeRecovery", "FlaskManaRecovery"],
    ),
    N::new(
        "recovery rate of life, mana and energy shield",
        &[
            "LifeRecoveryRate",
            "ManaRecoveryRate",
            "EnergyShieldRecoveryRate",
        ],
    ),
    N::new(
        "recovery rate of life and energy shield",
        &["LifeRecoveryRate", "EnergyShieldRecoveryRate"],
    ),
    N::new("flask recovery rate", &["FlaskRecoveryRate"]),
    N::new("maximum fortification", &["MaximumFortification"]),
    N::new("fortification", &["MinimumFortification"]),
    N::new("fortification duration", &["FortifyDuration"]),
    N::new("cooldown use", &["AdditionalCooldownUses"]),
    N::new("cooldown uses", &["AdditionalCooldownUses"]),
];

/// Whole-line templates (`specialModList`) for real `PoE 1` builds.
pub(super) static REAL_SPECIALS: &[(&str, Build)] = &[
    (
        "regenerate # life per second for each #% uncapped @ resistance",
        |c| {
            let elem = c.texts.first().map_or_default(|s| title(s));
            let pct = c.nums.get(1).copied().unwrap_or(1.0).max(1.0);
            vec![per_stat_mod(
                "LifeRegen",
                ModType::Base,
                num(c),
                &format!("{elem}ResistTotal"),
                1.0 / pct,
            )]
        },
    ),
    ("armour is increased by uncapped fire resistance", |_| {
        vec![Mod::flag("ArmourIncreasedByUncappedFireRes")]
    }),
    (
        "evasion rating is increased by uncapped cold resistance",
        |_| vec![Mod::flag("EvasionRatingIncreasedByUncappedColdRes")],
    ),
    (
        "you take #% reduced extra damage from critical strikes",
        |c| crit_extra_reduction(num(c), None),
    ),
    (
        "you take #% increased extra damage from critical strikes",
        |c| crit_extra_reduction(-num(c), None),
    ),
    (
        "you take #% reduced extra damage from critical strikes while affected by determination",
        |c| crit_extra_reduction(num(c), Some(ModTag::condition("AffectedByDetermination"))),
    ),
    ("take no extra damage from critical strikes", |_| {
        crit_extra_reduction(
            100.0,
            Some(ModTag::GlobalEffect {
                effect_type: "Global".to_owned(),
                effect_name: String::new(),
            }),
        )
    }),
    ("#% chance to gain elusive on kill", |_| {
        vec![Mod::flag("Condition:CanBeElusive")]
    }),
    ("#% chance to gain elusive on critical strike", |_| {
        vec![Mod::flag("Condition:CanBeElusive")]
    }),
    ("you take no extra damage from critical strikes", |_| {
        crit_extra_reduction(100.0, None)
    }),
    (
        "you take no extra damage from critical strikes while elusive",
        |_| crit_extra_reduction(100.0, Some(ModTag::condition("Elusive"))),
    ),
    (
        "take no extra damage from critical strikes if energy shield recharge started recently",
        |_| {
            crit_extra_reduction(
                100.0,
                Some(ModTag::condition("EnergyShieldRechargeRecently")),
            )
        },
    ),
    (
        "take no extra damage from critical strikes if you have taken a critical strike recently",
        |_| crit_extra_reduction(100.0, Some(ModTag::condition("BeenCritRecently"))),
    ),
    (
        "take no extra damage from critical strikes if you have a magic ring in left slot",
        |_| {
            crit_extra_reduction(
                100.0,
                Some(ModTag::GlobalEffect {
                    effect_type: "Global".to_owned(),
                    effect_name: String::new(),
                }),
            )
            .into_iter()
            .map(|m| m.with_tag(ModTag::condition("MagicItemInRing 1")))
            .collect()
        },
    ),
    (
        "#% more attack damage if accuracy rating is higher than maximum life",
        |c| precise_technique(num(c)),
    ),
    (
        "$ to maximum life per allocated journey tattoo of the body",
        |c| journey_tattoo("Life", "JourneyTattooBody", num(c)),
    ),
    (
        "$ to maximum energy shield per allocated journey tattoo of the soul",
        |c| journey_tattoo("EnergyShield", "JourneyTattooSoul", num(c)),
    ),
    (
        "$ to maximum mana per allocated journey tattoo of the mind",
        |c| journey_tattoo("Mana", "JourneyTattooMind", num(c)),
    ),
    (
        "#% of your energy shield is added to your stun threshold",
        |c| {
            vec![
                Mod::flag("AddESToStunThreshold"),
                Mod::number("ESToStunThresholdPercent", ModType::Base, num(c)),
            ]
        },
    ),
    (
        "#% increased armour and energy shield from equipped body armour if equipped helmet, gloves and boots all have armour and energy shield",
        |c| armour_es_matching_slots(num(c)),
    ),
    (
        "elemental resistances are capped by your highest maximum elemental resistance instead",
        |_| vec![Mod::flag("ElementalResistMaxIsHighestResistMax")],
    ),
    (
        "leftmost # magic utility flasks constantly apply their flask effects to you",
        |c| {
            vec![Mod::number(
                "LeftActiveMagicUtilityFlasks",
                ModType::Base,
                num(c),
            )]
        },
    ),
    (
        "rightmost # magic utility flasks constantly apply their flask effects to you",
        |c| {
            vec![Mod::number(
                "RightActiveMagicUtilityFlasks",
                ModType::Base,
                num(c),
            )]
        },
    ),
    ("utility flasks are disabled", |_| {
        vec![Mod::flag("UtilityFlasksDoNotApplyToPlayer")]
    }),
    ("+1 ring slot", |_| vec![Mod::flag("AdditionalRingSlot")]),
    (
        "auras from your skills have #% increased effect on you for each herald affecting you",
        |c| purposeful_harbinger(num(c), None),
    ),
    (
        "aura buffs from skills have #% increased effect on you for each herald affecting you",
        |c| purposeful_harbinger(num(c), None),
    ),
    (
        "auras from your skills have #% increased effect on you for each herald affecting you, up to #%",
        |c| purposeful_harbinger(num(c), c.nums.get(1).copied()),
    ),
    (
        "aura buffs from skills have #% increased effect on you for each herald affecting you, up to #%",
        |c| purposeful_harbinger(num(c), c.nums.get(1).copied()),
    ),
    (
        "aura skills have #% more aura effect per #% of maximum mana they reserve",
        |c| {
            let div = c.nums.get(1).copied().unwrap_or(1.0).max(1.0);
            vec![
                per_stat_mod(
                    "AuraEffect",
                    ModType::More,
                    num(c),
                    "ManaReservedPercent",
                    div,
                )
                .with_tag(ModTag::SkillType {
                    skill_type: skill_type::AURA,
                    neg: false,
                }),
            ]
        },
    ),
    (
        "this jewel's socket has #% increased effect per allocated passive skill between it and your class' starting location",
        |c| jewel_data("jewelIncEffectFromClassStart", num(c)),
    ),
    ("quality does not increase physical damage", |_| {
        vec![Mod::number("AlternateQualityWeapon", ModType::Base, 1.0)]
    }),
    ("quality does not increase defences", |_| {
        vec![Mod::number("AlternateQualityArmour", ModType::Base, 1.0)]
    }),
    ("#% increased attack speed per 8% quality", |c| {
        vec![Mod::number(
            "AlternateQualityLocalAttackSpeedPer8Quality",
            ModType::Inc,
            num(c),
        )]
    }),
    ("#% increased critical strike chance per 4% quality", |c| {
        vec![Mod::number(
            "AlternateQualityLocalCritChancePer4Quality",
            ModType::Inc,
            num(c),
        )]
    }),
    ("grants #% increased elemental damage per #% quality", |c| {
        quality_scaled("ElementalDamage", ModType::Inc, c)
    }),
    ("grants #% increased accuracy per #% quality", |c| {
        quality_scaled("Accuracy", ModType::Inc, c)
    }),
    ("grants #% increased area of effect per #% quality", |c| {
        quality_scaled("AreaOfEffect", ModType::Inc, c)
    }),
    ("grants $ to maximum life per #% quality", |c| {
        quality_scaled("Life", ModType::Base, c)
    }),
    ("grants $ to maximum mana per #% quality", |c| {
        quality_scaled("Mana", ModType::Base, c)
    }),
    ("grants $ to strength per #% quality", |c| {
        quality_scaled("Str", ModType::Base, c)
    }),
    ("grants $ to dexterity per #% quality", |c| {
        quality_scaled("Dex", ModType::Base, c)
    }),
    ("grants $ to intelligence per #% quality", |c| {
        quality_scaled("Int", ModType::Base, c)
    }),
    ("grants $% to @ resistance per #% quality", |c| {
        let Some(elem) = c.texts.first().and_then(|w| damage_type(w)) else {
            return Vec::new();
        };
        if !matches!(elem, "Fire" | "Cold" | "Lightning") {
            return Vec::new();
        }
        quality_scaled(&format!("{elem}Resist"), ModType::Base, c)
    }),
    // Catalyst/heist display-only lines handled in item parsing:
    // Anoints apply through `cluster::anoints`. The entry stops the line from joining its
    // neighbours.
    ("allocates *", |c| {
        let name = c.texts.first().cloned().unwrap_or_default();
        vec![Mod::new(
            "GrantedPassive",
            ModType::List,
            ModValue::Text(name),
        )]
    }),
    ("grants # passive skill point", |c| {
        vec![Mod::number("ExtraPoints", ModType::Base, num(c))]
    }),
    ("grants # passive skill points", |c| {
        vec![Mod::number("ExtraPoints", ModType::Base, num(c))]
    }),
    ("your offering skills also affect you", |_| {
        offerings_affect_player(&[
            "Bone Offering",
            "Flesh Offering",
            "Spirit Offering",
            "Blood Offering",
        ])
    }),
    ("offering skills triggered this way also affect you", |_| {
        offerings_affect_player(&["Bone Offering", "Flesh Offering", "Spirit Offering"])
    }),
    ("#% increased * modifier magnitudes", |_| Vec::new()),
    ("#% reduced * modifier magnitudes", |_| Vec::new()),
    ("* modifier magnitudes are doubled", |_| Vec::new()),
    ("extra gore", |_| Vec::new()),
    ("mirrored", |_| Vec::new()),
    ("split", |_| Vec::new()),
    ("historic", |_| Vec::new()),
    ("passives in radius are conquered by the *", |_| Vec::new()),
    ("passives affected are conquered by the abyssal", |_| {
        Vec::new()
    }),
    ("all sockets are white", |_| Vec::new()),
    ("this item can be anointed by cassia", |_| Vec::new()),
    ("can have a second enchantment modifier", |_| Vec::new()),
];
