//! Critical strikes.

use pob_core::mod_db::ModFlags as MF;

use crate::mod_parser::modifier::{ModFields, base, enemy, flag, inc, minion, more, over};
use crate::mod_parser::skill_type::{ATTACK, CHANNEL};
use crate::mod_parser::specials::Special;
use crate::mod_parser::tag::{
    TagFields, cond, mult, not_cond, not_skill_type, percent_stat, skill_type, skills,
    stat_at_least_stat,
};

pub(super) static CRITICAL_STRIKES: &[Special] = &[
    // Crit
    ("your critical strike chance is lucky", |_| {
        vec![flag("CritChanceLucky")]
    }),
    (
        "your critical strike chance is lucky while on low life",
        |_| vec![flag("CritChanceLucky").tag(cond("LowLife"))],
    ),
    (
        "your critical strike chance is lucky while focus?sed",
        |_| vec![flag("CritChanceLucky").tag(cond("Focused"))],
    ),
    ("your critical strikes do not deal extra damage", |_| {
        vec![flag("NoCritMultiplier")]
    }),
    ("critical strikes do not deal extra damage", |_| {
        vec![flag("NoCritMultiplier")]
    }),
    (
        "critical strikes with this weapon do not deal extra damage",
        |_| vec![flag("NoCritMultiplier").tag(cond("{Hand}Attack"))],
    ),
    ("minion critical strikes do not deal extra damage", |_| {
        vec![minion(flag("NoCritMultiplier"))]
    }),
    (
        "lightning damage with non%-critical strikes is lucky",
        |_| vec![flag("LightningNoCritLucky")],
    ),
    ("your damage with critical strikes is lucky", |_| {
        vec![flag("CritLucky")]
    }),
    ("spell critical strike chance bifurcates", |_| {
        vec![flag("BifurcateCrit").flags(MF::SPELL)]
    }),
    ("critical strikes deal no damage", |_| {
        vec![more("Damage", -100.0).tag(cond("CriticalStrike"))]
    }),
    (
        "critical strike chance is increased by uncapped lightning resistance",
        |_| vec![flag("CritChanceIncreasedByUncappedLightningRes")],
    ),
    (
        "critical strike chance is increased by lightning resistance",
        |_| vec![flag("CritChanceIncreasedByLightningRes")],
    ),
    (
        "critical strike chance is increased by overcapped lightning resistance",
        |_| vec![flag("CritChanceIncreasedByOvercappedLightningRes")],
    ),
    (
        "barrage and frenzy have (%d+)%% increased critical strike chance per endurance charge",
        |c| {
            vec![
                inc("CritChance", c.num(1))
                    .tag(mult("EnduranceCharge"))
                    .tag(skills(&["Barrage", "Frenzy"])),
            ]
        },
    ),
    ("non%-critical strikes deal (%d+)%% damage", |c| {
        vec![
            more("Damage", -100.0 + c.num(1))
                .flags(MF::HIT)
                .tag(not_cond("CriticalStrike")),
        ]
    }),
    ("non%-critical strikes deal no damage", |_| {
        vec![
            more("Damage", -100.0)
                .flags(MF::HIT)
                .tag(not_cond("CriticalStrike")),
        ]
    }),
    ("non%-critical strikes deal (%d+)%% less damage", |c| {
        vec![
            more("Damage", -c.num(1))
                .flags(MF::HIT)
                .tag(not_cond("CriticalStrike")),
        ]
    }),
    (
        "spell skills always deal critical strikes on final repeat",
        |_| vec![flag("SpellSkillsAlwaysDealCriticalStrikesOnFinalRepeat").flags(MF::SPELL)],
    ),
    (
        "spell skills cannot deal critical strikes except on final repeat",
        |_| {
            vec![
                flag("SpellSkillsCannotDealCriticalStrikesExceptOnFinalRepeat").flags(MF::SPELL),
                flag("").tag(cond("alwaysFinalRepeat")),
            ]
        },
    ),
    (
        "critical strikes penetrate (%d+)%% of enemy elemental resistances while affected by zealotry",
        |c| {
            vec![
                base("ElementalPenetration", c.num(1))
                    .tag(cond("CriticalStrike"))
                    .tag(cond("AffectedByZealotry")),
            ]
        },
    ),
    (
        "attack critical strikes ignore enemy monster elemental resistances",
        |_| {
            vec![
                flag("IgnoreElementalResistances")
                    .tag(cond("CriticalStrike"))
                    .tag(skill_type(ATTACK)),
            ]
        },
    ),
    (
        "treats enemy monster elemental resistance values as inverted",
        |_| vec![base("HitsInvertEleResChance", 100.0).tag(cond("{Hand}Attack"))],
    ),
    (
        "treats enemy monster chaos resistance values as inverted",
        |_| vec![base("HitsInvertChaosResChance", 100.0).tag(cond("{Hand}Attack"))],
    ),
    (
        "([%+%-]%d+)%% to critical strike multiplier if you've shattered an enemy recently",
        |c| vec![base("CritMultiplier", c.num(1)).tag(cond("ShatteredEnemyRecently"))],
    ),
    (
        "(%d+)%% chance to gain a flask charge when you deal a critical strike",
        |c| vec![base("FlaskChargeOnCritChance", c.num(1))],
    ),
    (
        "gain a flask charge when you deal a critical strike",
        |_| vec![base("FlaskChargeOnCritChance", 100.0)],
    ),
    (
        "gain a flask charge when you deal a critical strike while affected by precision",
        |_| vec![base("FlaskChargeOnCritChance", 100.0).tag(cond("AffectedByPrecision"))],
    ),
    (
        "gain a flask charge when you deal a critical strike while at maximum frenzy charges",
        |_| {
            vec![
                base("FlaskChargeOnCritChance", 100.0)
                    .tag(stat_at_least_stat("FrenzyCharges", "FrenzyChargesMax")),
            ]
        },
    ),
    (
        "on non%-channelling attack, set a life flask with greater than %d+%% of maximum charges remaining to (%d+)%% for each charge removed this way, that attack gains %+(%d+)%% to damage over time multiplier",
        |c| {
            vec![
                base("DotMultiplier", c.num(2))
                    .tag(percent_stat("LifeFlaskCharges", 100.0 - c.num(1)).floor())
                    .tag(not_skill_type(CHANNEL))
                    .tag(skill_type(ATTACK)),
            ]
        },
    ),
    (
        "enemies poisoned by you cannot deal critical strikes",
        |_| {
            vec![
                enemy(flag("NeverCrit").tag(cond("Poisoned"))),
                enemy(flag("Condition:NeverCrit").tag(cond("Poisoned"))),
            ]
        },
    ),
    ("marked enemy cannot deal critical strikes", |_| {
        vec![
            enemy(flag("NeverCrit").tag(cond("Marked"))),
            enemy(flag("Condition:NeverCrit").tag(cond("Marked"))),
        ]
    }),
    ("marked enemy cannot evade attacks", |_| {
        vec![enemy(flag("CannotEvade").tag(cond("Marked")))]
    }),
    (
        "hits against you cannot be critical strikes if you've been stunned recently",
        |_| {
            vec![
                enemy(flag("NeverCrit")).tag(cond("StunnedRecently")),
                enemy(flag("Condition:NeverCrit")).tag(cond("StunnedRecently")),
            ]
        },
    ),
    ("nearby enemies cannot deal critical strikes", |_| {
        vec![enemy(flag("NeverCrit")), enemy(flag("Condition:NeverCrit"))]
    }),
    ("hits against you are always critical strikes", |_| {
        vec![
            enemy(flag("AlwaysCrit")),
            enemy(flag("Condition:AlwaysCrit")),
        ]
    }),
    ("your hits are always critical strikes", |_| {
        vec![over("CritChance", 100.0)]
    }),
    (
        "all hits are critical strikes while holding a fishing rod",
        |_| vec![over("CritChance", 100.0).tag(cond("UsingFishing"))],
    ),
    (
        "all hits with your next non%-channelling attack within (%d+) seconds of taking a critical strike will be critical strikes",
        |_| {
            vec![
                over("CritChance", 100.0)
                    .tag(cond("BeenCritRecently"))
                    .tag(not_skill_type(CHANNEL))
                    .tag(skill_type(ATTACK)),
            ]
        },
    ),
    (
        "hits have (%d+)%% increased critical strike chance against you",
        |c| vec![inc("EnemyCritChance", c.num(1))],
    ),
    (
        "stuns from critical strikes have (%d+)%% increased duration",
        |c| vec![inc("EnemyStunDurationOnCrit", c.num(1))],
    ),
    ("your critical strike multiplier is (%d+)%%", |c| {
        vec![over("CritMultiplier", c.num(1))]
    }),
    (
        "base critical strike chance for attacks with weapons is ([%d%.]+)%%",
        |c| vec![over("WeaponBaseCritChance", c.num(1))],
    ),
    (
        "base critical strike chance of spells is the critical strike chance of y?o?u?r? ?main hand weapon",
        |_| vec![flag("BaseCritFromMainHand").flags(MF::SPELL)],
    ),
    // old wordings
    (
        "base spell critical strike chance of spells is equal to that of main hand weapon",
        |_| vec![flag("BaseCritFromMainHand").flags(MF::SPELL)],
    ),
    (
        "critical strike chance is (%d+)%% for hits with this weapon",
        |c| {
            vec![
                over("CritChance", c.num(1))
                    .flags(MF::HIT)
                    .tag(cond("{Hand}Attack"))
                    .tag(skill_type(ATTACK)),
            ]
        },
    ),
    (
        "hits with this weapon have %+(%d+)%% to critical strike multiplier per enemy power",
        |c| {
            vec![
                base("CritMultiplier", c.num(1))
                    .flags(MF::HIT)
                    .tag(cond("{Hand}Attack"))
                    .tag(skill_type(ATTACK))
                    .tag(mult("EnemyPower")),
            ]
        },
    ),
    ("maximum critical strike chance is (%d+)%%", |c| {
        vec![over("CritChanceCap", c.num(1))]
    }),
    (
        "your critical strikes have a (%d+)%% chance to deal double damage",
        |c| vec![base("DoubleDamageChanceOnCrit", c.num(1))],
    ),
    (
        "(%d+)%% increased critical strike chance with spells which remove the maximum number of seals",
        |c| vec![inc("MaxSealCrit", c.num(1))],
    ),
];
