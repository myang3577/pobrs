//! Bleeding, impale, and poison.

use pob_core::mod_db::{KeywordFlags as KF, ModFlags as MF};

use crate::mod_parser::modifier::{ModFields, base, flag, inc, min, more, text_list};
use crate::mod_parser::skill_type::{ATTACK, TRIGGERED};
use crate::mod_parser::specials::Special;
use crate::mod_parser::tag::{
    cond, distance_ramp, enemy_cond, mult, skill_type, skills, skills_exact, stat_at_least_stat,
};

pub(super) static BLEED_POISON: &[Special] = &[
    // Bleed
    ("melee attacks cause bleeding", |_| {
        vec![base("BleedChance", 100.0).flags(MF::MELEE)]
    }),
    ("attacks cause bleeding when hitting cursed enemies", |_| {
        vec![
            base("BleedChance", 100.0)
                .flags(MF::ATTACK)
                .tag(enemy_cond("Cursed")),
        ]
    }),
    ("melee critical strikes cause bleeding", |_| {
        vec![
            base("BleedChance", 100.0)
                .flags(MF::MELEE)
                .tag(cond("CriticalStrike")),
        ]
    }),
    ("causes bleeding on melee critical strike", |_| {
        vec![
            base("BleedChance", 100.0)
                .flags(MF::MELEE)
                .tag(cond("CriticalStrike")),
        ]
    }),
    ("melee critical strikes poison the enemy", |_| {
        vec![
            base("PoisonChance", 100.0)
                .flags(MF::MELEE)
                .tag(cond("CriticalStrike")),
        ]
    }),
    (
        "melee critical strikes have (%d+)%% chance to cause bleeding",
        |c| {
            vec![
                base("BleedChance", c.num(1))
                    .flags(MF::MELEE)
                    .tag(cond("CriticalStrike")),
            ]
        },
    ),
    (
        "attacks always inflict bleeding while you have cat's stealth",
        |_| {
            vec![
                base("BleedChance", 100.0)
                    .flags(MF::ATTACK)
                    .tag(cond("AffectedByCat'sStealth")),
            ]
        },
    ),
    (
        "you have crimson dance while you have cat's stealth",
        |_| vec![text_list("Keystone", "Crimson Dance").tag(cond("AffectedByCat'sStealth"))],
    ),
    (
        "you have crimson dance if you have dealt a critical strike recently",
        |_| vec![text_list("Keystone", "Crimson Dance").tag(cond("CritRecently"))],
    ),
    ("bleeding you inflict deals damage (%d+)%% faster", |c| {
        vec![inc("BleedFaster", c.num(1))]
    }),
    (
        "bleeding you inflict on non%-bleeding enemies deals (%d+)%% more damage",
        |c| {
            vec![
                more("Damage", c.num(1))
                    .keywords(KF::BLEED)
                    .tag(cond("SingleBleed")),
            ]
        },
    ),
    (
        "(%d+)%% chance for bleeding inflicted with this weapon to deal (%d+)%% more damage",
        |c| {
            vec![
                more("Damage", c.num(2) * c.num(1) / 100.0)
                    .keywords(KF::BLEED)
                    .tag(cond("{Hand}Attack"))
                    .tag(skill_type(ATTACK)),
            ]
        },
    ),
    (
        "(%d+)%% chance for bleeding inflicted with cobra lash or venom gyre to deal (%d+)%% more damage",
        |c| {
            vec![
                more("Damage", c.num(2) * c.num(1) / 100.0)
                    .keywords(KF::BLEED)
                    .tag(skills_exact(&["Cobra Lash", "Venom Gyre"])),
            ]
        },
    ),
    (
        "bleeding you inflict deals damage (%d+)%% faster per frenzy charge",
        |c| vec![inc("BleedFaster", c.num(1)).tag(mult("FrenzyCharge"))],
    ),
    (
        "rain of arrows and toxic rain deal (%d+)%% more damage with bleeding",
        |c| {
            vec![
                more("Damage", c.num(1))
                    .keywords(KF::BLEED)
                    .tag(skills(&["Rain of Arrows", "Toxic Rain"])),
            ]
        },
    ),
    // Impale and Bleed
    (
        "(%d+)%% increased effect of impales inflicted by hits that also inflict bleeding",
        |c| vec![inc("ImpaleEffectOnBleed", c.num(1)).keywords(KF::HIT)],
    ),
    (
        "(%d+)%% chance for blade vortex and blade blast to impale enemies on hit",
        |c| vec![base("ImpaleChance", c.num(1)).tag(skills(&["Blade Vortex", "Blade Blast"]))],
    ),
    ("critical strikes with spells inflict impale", |_| {
        vec![
            base("ImpaleChance", 100.0)
                .flags(MF::SPELL)
                .tag(cond("CriticalStrike")),
        ]
    }),
    (
        "(%d+)%% chance on hitting an enemy for all impales on that enemy to last for an additional hit",
        |c| vec![base("ImpaleAdditionalDurationChance", c.num(1))],
    ),
    (
        "projectiles gain impale effect as they travel farther, causing impales they inflict to have up to (%d+)%% increased effect",
        |c| {
            vec![
                inc("ImpaleEffect", c.num(1))
                    .flags(MF::PROJECTILE)
                    .tag(distance_ramp(&[(35.0, 0.0), (70.0, 1.0)])),
            ]
        },
    ),
    // Poison and Bleed
    (
        "(%d+)%% increased damage with bleeding inflicted on poisoned enemies",
        |c| {
            vec![
                inc("Damage", c.num(1))
                    .keywords(KF::BLEED)
                    .tag(enemy_cond("Poisoned")),
            ]
        },
    ),
    // Poison
    ("y?o?u?r? ?fire damage can poison", |_| {
        vec![flag("FireCanPoison")]
    }),
    ("y?o?u?r? ?cold damage can poison", |_| {
        vec![flag("ColdCanPoison")]
    }),
    ("y?o?u?r? ?lightning damage can poison", |_| {
        vec![flag("LightningCanPoison")]
    }),
    ("all damage from hits can poison", |_| {
        vec![
            flag("FireCanPoison"),
            flag("ColdCanPoison"),
            flag("LightningCanPoison"),
        ]
    }),
    ("all damage can poison", |_| {
        vec![
            flag("FireCanPoison"),
            flag("ColdCanPoison"),
            flag("LightningCanPoison"),
        ]
    }),
    ("all damage with triggered spells can poison", |_| {
        vec![
            flag("FireCanPoison")
                .keywords(KF::SPELL)
                .tag(skill_type(TRIGGERED)),
            flag("ColdCanPoison")
                .keywords(KF::SPELL)
                .tag(skill_type(TRIGGERED)),
            flag("LightningCanPoison")
                .keywords(KF::SPELL)
                .tag(skill_type(TRIGGERED)),
        ]
    }),
    ("all damage from hits with this weapon can poison", |_| {
        vec![
            flag("FireCanPoison")
                .tag(cond("{Hand}Attack"))
                .tag(skill_type(ATTACK)),
            flag("ColdCanPoison")
                .tag(cond("{Hand}Attack"))
                .tag(skill_type(ATTACK)),
            flag("LightningCanPoison")
                .tag(cond("{Hand}Attack"))
                .tag(skill_type(ATTACK)),
        ]
    }),
    (
        "all damage inflicts poison while affected by glorious madness",
        |_| {
            vec![
                base("PoisonChance", 100.0).tag(cond("AffectedByGloriousMadness")),
                flag("FireCanPoison").tag(cond("AffectedByGloriousMadness")),
                flag("ColdCanPoison").tag(cond("AffectedByGloriousMadness")),
                flag("LightningCanPoison").tag(cond("AffectedByGloriousMadness")),
            ]
        },
    ),
    (
        "all damage from blast rain and artillery ballista hits can poison",
        |_| {
            vec![
                flag("FireCanPoison").tag(skills_exact(&["Blast Rain", "Artillery Ballista"])),
                flag("ColdCanPoison").tag(skills_exact(&["Blast Rain", "Artillery Ballista"])),
                flag("LightningCanPoison").tag(skills_exact(&["Blast Rain", "Artillery Ballista"])),
            ]
        },
    ),
    (
        "all damage from hits with freezing pulse and eye of winter can poison",
        |_| {
            vec![
                flag("FireCanPoison").tag(skills(&["Freezing Pulse", "Eye of Winter"])),
                flag("ColdCanPoison").tag(skills(&["Freezing Pulse", "Eye of Winter"])),
                flag("LightningCanPoison").tag(skills(&["Freezing Pulse", "Eye of Winter"])),
            ]
        },
    ),
    ("your chaos damage poisons enemies", |_| {
        vec![base("ChaosPoisonChance", 100.0)]
    }),
    (
        "your chaos damage has (%d+)%% chance to poison enemies",
        |c| vec![base("ChaosPoisonChance", c.num(1))],
    ),
    ("melee attacks poison on hit", |_| {
        vec![base("PoisonChance", 100.0).flags(MF::MELEE)]
    }),
    ("triggered spells poison on hit", |_| {
        vec![
            base("PoisonChance", 100.0)
                .keywords(KF::SPELL)
                .tag(skill_type(TRIGGERED)),
        ]
    }),
    (
        "melee critical strikes have (%d+)%% chance to poison the enemy",
        |c| {
            vec![
                base("PoisonChance", c.num(1))
                    .flags(MF::MELEE)
                    .tag(cond("CriticalStrike")),
            ]
        },
    ),
    (
        "critical strikes with daggers have a (%d+)%% chance to poison the enemy",
        |c| {
            vec![
                base("PoisonChance", c.num(1))
                    .flags(MF::DAGGER)
                    .tag(cond("CriticalStrike")),
            ]
        },
    ),
    ("critical strikes with daggers poison the enemy", |_| {
        vec![
            base("PoisonChance", 100.0)
                .flags(MF::DAGGER)
                .tag(cond("CriticalStrike")),
        ]
    }),
    ("poison cursed enemies on hit", |_| {
        vec![base("PoisonChance", 100.0).tag(enemy_cond("Cursed"))]
    }),
    ("all damage can ignite against cursed enemies", |_| {
        vec![
            flag("PhysicalCanIgnite").tag(enemy_cond("Cursed")),
            flag("ColdCanIgnite").tag(enemy_cond("Cursed")),
            flag("LightningCanIgnite").tag(enemy_cond("Cursed")),
            flag("ChaosCanIgnite").tag(enemy_cond("Cursed")),
        ]
    }),
    ("all damage can shock against cursed enemies", |_| {
        vec![
            flag("PhysicalCanShock").tag(enemy_cond("Cursed")),
            flag("FireCanShock").tag(enemy_cond("Cursed")),
            flag("ColdCanShock").tag(enemy_cond("Cursed")),
            flag("ChaosCanShock").tag(enemy_cond("Cursed")),
        ]
    }),
    ("all damage can freeze against cursed enemies", |_| {
        vec![
            flag("PhysicalCanFreeze").tag(enemy_cond("Cursed")),
            flag("LightningCanFreeze").tag(enemy_cond("Cursed")),
            flag("FireCanFreeze").tag(enemy_cond("Cursed")),
            flag("ChaosCanFreeze").tag(enemy_cond("Cursed")),
        ]
    }),
    ("always poison on hit against cursed enemies", |_| {
        vec![base("PoisonChance", 100.0).tag(enemy_cond("Cursed"))]
    }),
    (
        "wh[ie][ln]e? at maximum frenzy charges, attacks poison enemies",
        |_| {
            vec![
                base("PoisonChance", 100.0)
                    .flags(MF::ATTACK)
                    .tag(stat_at_least_stat("FrenzyCharges", "FrenzyChargesMax")),
            ]
        },
    ),
    (
        "traps and mines have a (%d+)%% chance to poison on hit",
        |c| vec![base("PoisonChance", c.num(1)).keywords(KF::TRAP | KF::MINE)],
    ),
    ("poisons you inflict deal damage (%d+)%% faster", |c| {
        vec![inc("PoisonFaster", c.num(1))]
    }),
    ("poisons you inflict deal damage (%d+)%% slower", |c| {
        vec![inc("PoisonFaster", -c.num(1))]
    }),
    (
        "(%d+)%% chance for poisons inflicted with this weapon to deal (%d+)%% more damage",
        |c| {
            vec![
                more("Damage", c.num(2) * c.num(1) / 100.0)
                    .keywords(KF::POISON)
                    .tag(cond("{Hand}Attack"))
                    .tag(skill_type(ATTACK)),
            ]
        },
    ),
    (
        "(%d+)%% chance for poisons inflicted with blast rain or artillery balls?i?s?ta to deal (%d+)%% more damage",
        |c| {
            vec![
                more("Damage", c.num(2) * c.num(1) / 100.0)
                    .keywords(KF::POISON)
                    .tag(skills_exact(&["Blast Rain", "Artillery Ballista"])),
            ]
        },
    ),
    (
        "(%d+)%% chance for poisons inflicted with freezing pulse and eye of winter to deal (%d+)%% more damage",
        |c| {
            vec![
                more("Damage", c.num(2) * c.num(1) / 100.0)
                    .keywords(KF::POISON)
                    .tag(skills(&["Freezing Pulse", "Eye of Winter"])),
            ]
        },
    ),
    (
        "poisons you inflict on non%-poisoned enemies deal (%d+)%% increased damage",
        |c| {
            vec![
                inc("Damage", c.num(1))
                    .keywords(KF::POISON)
                    .tag(cond("NonPoisonedOnly")),
            ]
        },
    ),
    (
        "poisons inflicted by sunder or ground slam on non%-poisoned enemies deal (%d+)%% increased damage",
        |c| {
            vec![
                inc("Damage", c.num(1))
                    .keywords(KF::POISON)
                    .tag(cond("NonPoisonedOnly"))
                    .tag(skills(&["Sunder", "Ground Slam"])),
            ]
        },
    ),
    ("poisons on you expire (%d+)%% slower", |c| {
        vec![base("SelfPoisonDebuffExpirationRate", -c.num(1))]
    }),
    (
        "(%d+)%% chance to inflict an additional poison on the same target when you inflict poison",
        |c| vec![base("AdditionalPoisonChance", c.num(1))],
    ),
    (
        "inflict (%d+) additional poisons? on the same target when you inflict poisons? with this weapon",
        |c| vec![base("AdditionalPoisonStacks", c.num(1)).tag(cond("{Hand}Attack"))],
    ),
    (
        "inflict an additional poison on the same target when you inflict poison with this weapon",
        |_| vec![base("AdditionalPoisonStacks", 1.0).tag(cond("{Hand}Attack"))],
    ),
    (
        "cannot poison enemies with at least (%d+) poisons? on them",
        |c| vec![min("PoisonStackLimit", c.num(1))],
    ),
    ("cannot inflict multiple poisons in the same hit", |_| {
        vec![flag("CannotMultiplePoison")]
    }),
    (
        "wither on hit with this weapon against enemies with at least (%d+) poisons on them",
        |_| vec![flag("Condition:CanWither")],
    ),
];
