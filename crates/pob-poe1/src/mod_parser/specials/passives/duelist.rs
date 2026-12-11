//! Lines of the Champion, the Gladiator, and the Slayer.

use pob_core::mod_db::{KeywordFlags as KF, ModFlags as MF};

use crate::mod_parser::modifier::{
    ModFields, ally_aura, aura, base, enemy, flag, inc, max, more, over,
};
use crate::mod_parser::skill_type::RETALIATION;
use crate::mod_parser::specials::Special;
use crate::mod_parser::tag::{
    TagFields, cond, enemy_cond, global_unscalable, melee_proximity, mult, skill_type,
    stat_at_least_stat,
};

pub(super) static DUELIST: &[Special] = &[
    // Champion
    ("cannot be stunned while you have fortify", |_| {
        vec![flag("StunImmune").tag(cond("Fortified"))]
    }),
    ("cannot be stunned while fortified", |_| {
        vec![flag("StunImmune").tag(cond("Fortified"))]
    }),
    (
        "you cannot be stunned while at maximum endurance charges",
        |_| {
            vec![flag("StunImmune").tag(stat_at_least_stat(
                "EnduranceCharges",
                "EnduranceChargesMax",
            ))]
        },
    ),
    ("fortify", |_| vec![flag("Condition:Fortified")]),
    ("you have your maximum fortification", |_| {
        vec![
            flag("Condition:Fortified"),
            flag("Condition:HaveMaxFortification"),
        ]
    }),
    ("you have (%d+) fortification", |c| {
        vec![base("MinimumFortification", c.num(1))]
    }),
    (
        "nearby allies count as having fortification equal to yours",
        |_| {
            vec![ally_aura(
                flag("YourFortifyEqualToParent").tag(global_unscalable()),
            )]
        },
    ),
    ("enemies taunted by you cannot evade attacks", |_| {
        vec![enemy(flag("CannotEvade").tag(cond("Taunted")))]
    }),
    (
        "if you've impaled an enemy recently, you and nearby allies have %+(%d+) to armour",
        |c| vec![aura(base("Armour", c.num(1))).tag(cond("ImpaledRecently"))],
    ),
    (
        "your hits permanently intimidate enemies that are on full life",
        |_| {
            vec![enemy(
                flag("Condition:Intimidated").tag(cond("ChampionIntimidate")),
            )]
        },
    ),
    (
        "you and allies affected by your placed banners regenerate ([%d%.]+)%% of life per second for each stage",
        |c| {
            vec![aura(
                base("LifeRegenPercent", c.num(1))
                    .tag(cond("AffectedByPlacedBanner"))
                    .tag(mult("BannerValour")),
            )]
        },
    ),
    (
        "you and allies near your banner regenerate ([%d%.]+)%% of life per second for each valour consumed for that banner",
        |c| {
            vec![aura(
                base("LifeRegenPercent", c.num(1))
                    .tag(cond("AffectedByPlacedBanner"))
                    .tag(mult("BannerValour")),
            )]
        },
    ),
    // Gladiator
    (
        "chance to block spell damage is equal to chance to block attack damage",
        |_| vec![flag("SpellBlockChanceIsBlockChance")],
    ),
    (
        "maximum chance to block spell damage is equal to maximum chance to block attack damage",
        |_| vec![flag("SpellBlockChanceMaxIsBlockChanceMax")],
    ),
    (
        "attack damage is lucky if you[' ]h?a?ve blocked in the past (%d+) seconds",
        |_| {
            vec![
                flag("LuckyHits")
                    .flags(MF::ATTACK)
                    .tag(cond("BlockedRecently")),
            ]
        },
    ),
    (
        "attack damage while dual wielding is lucky if you[' ]h?a?ve blocked in the past (%d+) seconds",
        |_| {
            vec![
                flag("LuckyHits")
                    .flags(MF::ATTACK)
                    .tag(cond("BlockedRecently"))
                    .tag(cond("DualWielding")),
            ]
        },
    ),
    (
        "hits ignore enemy monster physical damage reduction if you[' ]h?a?ve blocked in the past (%d+) seconds",
        |_| vec![flag("IgnoreEnemyPhysicalDamageReduction").tag(cond("BlockedRecently"))],
    ),
    (
        "(%d+)%% more attack and movement speed per challenger charge",
        |c| {
            vec![
                more("Speed", c.num(1))
                    .flags(MF::ATTACK)
                    .tag(mult("ChallengerCharge")),
                more("MovementSpeed", c.num(1)).tag(mult("ChallengerCharge")),
            ]
        },
    ),
    (
        "gain (%d+)%% chance to block from equipped shield instead of the shield's value",
        |c| vec![over("ReplaceShieldBlock", c.num(1)).tag(cond("UsingShield"))],
    ),
    (
        "deal (%d+)%% more damage with hits and ailments to rare and unique enemies for each second they've ever been in your presence, up to a maximum of (%d+)%%",
        |c| {
            vec![
                more("Damage", c.num(1))
                    .keywords(KF::HIT | KF::AILMENT)
                    .tag(mult("EnemyPresenceSeconds").actor("enemy").limit(c.num(2)))
                    .tag(enemy_cond("RareOrUnique")),
            ]
        },
    ),
    (
        "deal (%d+)%% more damage with hits and ailments to rare and unique enemies for every (%d+) seconds they've ever been in your presence, up to a maximum of (%d+)%%",
        |c| {
            vec![
                more("Damage", c.num(1))
                    .keywords(KF::HIT | KF::AILMENT)
                    .tag(
                        mult("EnemyPresenceSeconds")
                            .actor("enemy")
                            .div(c.num(2))
                            .limit(c.num(3)),
                    )
                    .tag(enemy_cond("RareOrUnique")),
            ]
        },
    ),
    (
        "(%d+)%% more damage with hits and ailments against enemies that are on low life while you are wielding an axe",
        |c| {
            vec![
                more("Damage", c.num(1))
                    .keywords(KF::HIT | KF::AILMENT)
                    .tag(enemy_cond("LowLife"))
                    .tag(cond("UsingAxe")),
            ]
        },
    ),
    ("retaliation skills have (%d+)%% increased speed", |c| {
        vec![
            inc("Speed", c.num(1)).tag(skill_type(RETALIATION)),
            inc("WarcrySpeed", c.num(1))
                .keywords(KF::WARCRY)
                .tag(skill_type(RETALIATION)),
        ]
    }),
    // Slayer
    (
        "deal up to (%d+)%% more melee damage to enemies, based on proximity",
        |c| {
            vec![
                more("Damage", c.num(1))
                    .flags(MF::ATTACK | MF::MELEE)
                    .tag(melee_proximity(1.0)),
            ]
        },
    ),
    ("cannot be stunned while leeching", |_| {
        vec![flag("StunImmune").tag(cond("Leeching"))]
    }),
    ("you are immune to bleeding while leeching", |_| {
        vec![flag("BleedImmune").tag(cond("Leeching"))]
    }),
    ("life leech effects are not removed at full life", |_| {
        vec![flag("CanLeechLifeOnFullLife")]
    }),
    (
        "life leech effects are not removed when unreserved life is filled",
        |_| vec![flag("CanLeechLifeOnFullLife")],
    ),
    (
        "energy shield leech effects from attacks are not removed at full energy shield",
        |_| vec![flag("CanLeechEnergyShieldOnFullEnergyShield")],
    ),
    ("cannot take reflected physical damage", |_| {
        vec![more("PhysicalReflectedDamageTaken", -100.0).tag(global_unscalable())]
    }),
    (
        "gain (%d+)%% increased movement speed for 20 seconds when you kill an enemy",
        |c| vec![inc("MovementSpeed", c.num(1)).tag(cond("KilledRecently"))],
    ),
    (
        "gain (%d+)%% increased attack speed for 20 seconds when you kill a rare or unique enemy",
        |c| {
            vec![
                inc("Speed", c.num(1))
                    .flags(MF::ATTACK)
                    .tag(cond("KilledUniqueEnemy")),
            ]
        },
    ),
    (
        "kill enemies that have (%d+)%% or lower life when hit by your skills",
        |c| vec![max("CullPercent", c.num(1))],
    ),
    ("you are unaffected by bleeding while leeching", |_| {
        vec![more("SelfBleedEffect", -100.0).tag(cond("Leeching"))]
    }),
];
