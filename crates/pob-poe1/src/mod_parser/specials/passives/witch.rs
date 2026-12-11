//! Lines of the Necromancer and the Occultist.

use pob_core::mod_db::ModValue;

use crate::mod_parser::modifier::{
    ModFields, aura, base, enemy, flag, inc, minion, more, skill_data, skill_mod,
};
use crate::mod_parser::specials::Special;
use crate::mod_parser::tag::{
    TagFields, cond, enemy_cond, global_effect, mult, mult_at_least, percent_stat, skills_exact,
};

pub(super) static WITCH: &[Special] = &[
    // Necromancer
    (
        "offerings you create also grant (%d+)%% increased damage",
        |c| {
            vec![
                skill_mod(inc("Damage", c.num(1)).tag(global_effect("Buff", ""))).tag(
                    skills_exact(&[
                        "Bone Offering",
                        "Flesh Offering",
                        "Spirit Offering",
                        "Blood Offering",
                    ]),
                ),
            ]
        },
    ),
    ("your offering skills also affect you", |_| {
        vec![
            skill_mod(skill_data("buffNotPlayer", ModValue::Bool(false))).tag(skills_exact(&[
                "Bone Offering",
                "Flesh Offering",
                "Spirit Offering",
                "Blood Offering",
            ])),
        ]
    }),
    ("your offerings have (%d+)%% reduced effect on you", |c| {
        vec![
            skill_mod(inc("BuffEffectOnPlayer", -c.num(1))).tag(skills_exact(&[
                "Bone Offering",
                "Flesh Offering",
                "Spirit Offering",
                "Blood Offering",
            ])),
        ]
    }),
    ("your offerings have (%d+)%% increased effect on you", |c| {
        vec![
            skill_mod(inc("BuffEffectOnPlayer", c.num(1))).tag(skills_exact(&[
                "Bone Offering",
                "Flesh Offering",
                "Spirit Offering",
                "Blood Offering",
            ])),
        ]
    }),
    (
        "if you've consumed a corpse recently, you and your minions have (%d+)%% increased area of effect",
        |c| {
            vec![
                inc("AreaOfEffect", c.num(1)).tag(cond("ConsumedCorpseRecently")),
                minion(inc("AreaOfEffect", c.num(1))).tag(cond("ConsumedCorpseRecently")),
            ]
        },
    ),
    (
        "with at least one nearby corpse, you and nearby allies deal (%d+)%% more damage",
        |c| vec![aura(more("Damage", c.num(1))).tag(mult_at_least("NearbyCorpse", 1.0))],
    ),
    (
        "with at least one nearby corpse, nearby enemies deal (%d+)%% reduced damage",
        |c| vec![enemy(inc("Damage", -c.num(1))).tag(mult_at_least("NearbyCorpse", 1.0))],
    ),
    (
        "for each nearby corpse, you and nearby allies regenerate ([%d%.]+)%% of energy shield per second, up to ([%d%.]+)%% per second",
        |c| {
            vec![
                aura(base("EnergyShieldRegenPercent", c.num(1)))
                    .tag(mult("NearbyCorpse").limit(c.num(2)).limit_total()),
            ]
        },
    ),
    (
        "for each nearby corpse, you and nearby allies regenerate (%d+) mana per second, up to (%d+) per second",
        |c| {
            vec![
                aura(base("ManaRegen", c.num(1)))
                    .tag(mult("NearbyCorpse").limit(c.num(2)).limit_total()),
            ]
        },
    ),
    (
        "(%d+)%% increased attack and cast speed for each corpse consumed recently, up to a maximum of (%d+)%%",
        |c| {
            vec![
                inc("Speed", c.num(1))
                    .tag(mult("CorpseConsumedRecently").limit(c.num(2) / c.num(1))),
            ]
        },
    ),
    (
        "enemies near corpses you spawned recently are chilled and shocked",
        |_| {
            vec![
                enemy(flag("Condition:Chilled")).tag(cond("SpawnedCorpseRecently")),
                enemy(flag("Condition:Shocked")).tag(cond("SpawnedCorpseRecently")),
                base("ChillBase", 10.0).tag(cond("SpawnedCorpseRecently")),
                base("ShockBase", 15.0).tag(cond("SpawnedCorpseRecently")),
            ]
        },
    ),
    (
        "regenerate (%d+)%% of energy shield over 2 seconds when you consume a corpse",
        |c| {
            vec![
                base("EnergyShieldRegenPercent", c.num(1) / 2.0)
                    .tag(cond("ConsumedCorpseInPast2Sec")),
            ]
        },
    ),
    (
        "regenerate (%d+)%% of mana over 2 seconds when you consume a corpse",
        |c| {
            vec![
                base("ManaRegen", 1.0)
                    .tag(percent_stat("Mana", c.num(1) / 2.0))
                    .tag(cond("ConsumedCorpseInPast2Sec")),
            ]
        },
    ),
    (
        "corpses you spawn have (%d+)%% increased maximum life",
        |c| vec![inc("CorpseLife", c.num(1))],
    ),
    ("corpses you spawn have (%d+)%% reduced maximum life", |c| {
        vec![inc("CorpseLife", -c.num(1))]
    }),
    (
        "minions gain added physical damage equal to (%d+)%% of maximum energy shield on your equipped helmet",
        |c| {
            vec![
                minion(
                    base("PhysicalMin", 1.0)
                        .tag(percent_stat("EnergyShieldOnHelmet", c.num(1)).actor("parent")),
                ),
                minion(
                    base("PhysicalMax", 1.0)
                        .tag(percent_stat("EnergyShieldOnHelmet", c.num(1)).actor("parent")),
                ),
            ]
        },
    ),
    // Occultist
    (
        "when you kill an enemy, for each curse on that enemy, gain (%d+)%% of non%-chaos damage as extra chaos damage for 4 seconds",
        |c| {
            vec![
                base("NonChaosDamageGainAsChaos", c.num(1))
                    .tag(cond("KilledRecently"))
                    .tag(mult("CurseOnEnemy")),
            ]
        },
    ),
    ("cannot be stunned while you have energy shield", |_| {
        vec![flag("StunImmune").tag(cond("HaveEnergyShield"))]
    }),
    (
        "every second, inflict withered on nearby enemies for (%d+) seconds",
        |_| vec![flag("Condition:CanWither")],
    ),
    (
        "nearby hindered enemies deal (%d+)%% reduced damage over time",
        |c| vec![enemy(inc("DamageOverTime", -c.num(1))).tag(enemy_cond("Hindered"))],
    ),
    (
        "nearby chilled enemies deal (%d+)%% reduced damage with hits",
        |c| vec![enemy(inc("Damage", -c.num(1))).tag(enemy_cond("Chilled"))],
    ),
    (
        "gain spirit infusion every ?(%d?)%.?(%d?) seconds? while channelling a spell",
        |_| vec![flag("Condition:CanGainSpiritInfusion")],
    ),
];
