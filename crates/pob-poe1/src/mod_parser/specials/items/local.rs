//! Lines that change the item they are on.

use pob_core::mod_db::{KeywordFlags as KF, ModFlags as MF, ModValue};

use crate::mod_parser::modifier::{ModFields, base, flag, inc, list, more};
use crate::mod_parser::skill_type::ATTACK;
use crate::mod_parser::specials::Special;
use crate::mod_parser::specials::effects::{disabled_slot, unique_support};
use crate::mod_parser::tag::{cond, enemy_cond, mult, skill_type, slot_number};

pub(super) static LOCAL: &[Special] = &[
    // Item local modifiers
    ("has no sockets", |_| vec![flag("NoSockets")]),
    (
        "gems socketed always have the quality bonus from socket colour",
        |_| vec![flag("SocketAlwaysMatches")],
    ),
    ("cannot have non%-abyssal sockets", |_| {
        vec![flag("NoSockets")]
    }),
    ("socketed %a+ abyssal jewels will be consumed", |_| {
        Vec::new()
    }),
    ("one modifier from consumed jewels will be retained", |_| {
        Vec::new()
    }),
    ("reflects your o[tp][hp][eo][rs]i?t?e? ring", |_| Vec::new()),
    ("can be allflame crafted as if rare", |_| Vec::new()),
    ("cannot gain intangibility", |_| Vec::new()),
    ("has (%d+) sockets?", |c| {
        vec![base("SocketCount", c.num(1))]
    }),
    ("has (%d+) abyssal sockets?", |c| {
        vec![base("AbyssalSocketCount", c.num(1))]
    }),
    ("no physical damage", |_| {
        vec![
            list("WeaponData", &[("key", ModValue::from("PhysicalMin"))]),
            list("WeaponData", &[("key", ModValue::from("PhysicalMax"))]),
            list("WeaponData", &[("key", ModValue::from("PhysicalDPS"))]),
        ]
    }),
    ("has (%d+)%% increased elemental damage", |c| {
        vec![inc("LocalElementalDamage", c.num(1))]
    }),
    ("all attacks with this weapon are critical strikes", |_| {
        vec![list(
            "WeaponData",
            &[
                ("key", ModValue::from("CritChance")),
                ("value", ModValue::Number(100.0)),
            ],
        )]
    }),
    ("this weapon's critical strike chance is (%d+)%%", |c| {
        vec![list(
            "WeaponData",
            &[
                ("key", ModValue::from("CritChance")),
                ("value", ModValue::Number(c.num(1))),
            ],
        )]
    }),
    ("counts as dual wielding", |_| {
        vec![list(
            "WeaponData",
            &[
                ("key", ModValue::from("countsAsDualWielding")),
                ("value", ModValue::Bool(true)),
            ],
        )]
    }),
    ("counts as all one handed melee weapon types", |_| {
        vec![list(
            "WeaponData",
            &[
                ("key", ModValue::from("countsAsAll1H")),
                ("value", ModValue::Bool(true)),
            ],
        )]
    }),
    ("no block chance", |_| {
        vec![list(
            "ArmourData",
            &[
                ("key", ModValue::from("BlockChance")),
                ("value", ModValue::Number(0.0)),
            ],
        )]
    }),
    ("no chance to block", |_| {
        vec![list(
            "ArmourData",
            &[
                ("key", ModValue::from("BlockChance")),
                ("value", ModValue::Number(0.0)),
            ],
        )]
    }),
    ("has no energy shield", |_| {
        vec![list(
            "ArmourData",
            &[
                ("key", ModValue::from("EnergyShield")),
                ("value", ModValue::Number(0.0)),
            ],
        )]
    }),
    ("hits can't be evaded", |_| {
        vec![flag("CannotBeEvaded").tag(cond("{Hand}Attack"))]
    }),
    ("causes bleeding on hit", |_| {
        vec![base("BleedChance", 100.0).tag(cond("{Hand}Attack"))]
    }),
    ("poisonous hit", |_| {
        vec![base("PoisonChance", 100.0).tag(cond("{Hand}Attack"))]
    }),
    ("attacks with this weapon deal double damage", |_| {
        vec![
            base("DoubleDamageChance", 100.0)
                .flags(MF::HIT)
                .tag(cond("{Hand}Attack"))
                .tag(skill_type(ATTACK)),
        ]
    }),
    (
        "hits with this weapon gain (%d+)%% of physical damage as extra cold or lightning damage",
        |c| {
            vec![
                base("PhysicalDamageGainAsColdOrLightning", c.num(1))
                    .flags(MF::HIT)
                    .tag(cond("{Hand}Attack"))
                    .tag(skill_type(ATTACK)),
            ]
        },
    ),
    (
        "hits with this weapon shock enemies as though dealing (%d+)%% more damage",
        |c| {
            vec![
                more("ShockAsThoughDealing", c.num(1))
                    .flags(MF::HIT)
                    .tag(cond("{Hand}Attack"))
                    .tag(skill_type(ATTACK)),
            ]
        },
    ),
    (
        "hits with this weapon freeze enemies as though dealing (%d+)%% more damage",
        |c| {
            vec![
                more("FreezeAsThoughDealing", c.num(1))
                    .flags(MF::HIT)
                    .tag(cond("{Hand}Attack"))
                    .tag(skill_type(ATTACK)),
            ]
        },
    ),
    (
        "ignites inflicted with this weapon deal (%d+)%% more damage",
        |c| {
            vec![
                more("Damage", c.num(1))
                    .keywords(KF::IGNITE)
                    .tag(cond("{Hand}Attack"))
                    .tag(skill_type(ATTACK)),
            ]
        },
    ),
    (
        "hits with this weapon always ignite, freeze, and shock",
        |_| {
            vec![
                base("EnemyIgniteChance", 100.0)
                    .flags(MF::HIT)
                    .tag(cond("{Hand}Attack"))
                    .tag(skill_type(ATTACK)),
                base("EnemyFreezeChance", 100.0)
                    .flags(MF::HIT)
                    .tag(cond("{Hand}Attack"))
                    .tag(skill_type(ATTACK)),
                base("EnemyShockChance", 100.0)
                    .flags(MF::HIT)
                    .tag(cond("{Hand}Attack"))
                    .tag(skill_type(ATTACK)),
            ]
        },
    ),
    (
        "attacks with this weapon deal double damage to chilled enemies",
        |_| {
            vec![
                base("DoubleDamageChance", 100.0)
                    .flags(MF::HIT)
                    .tag(cond("{Hand}Attack"))
                    .tag(skill_type(ATTACK))
                    .tag(enemy_cond("Chilled")),
            ]
        },
    ),
    (
        "life leech from hits with this weapon applies instantly",
        |_| vec![base("InstantLifeLeech", 100.0).tag(cond("{Hand}Attack"))],
    ),
    ("life leech from hits with this weapon is instant", |_| {
        vec![base("InstantLifeLeech", 100.0).tag(cond("{Hand}Attack"))]
    }),
    ("mana leech from hits with this weapon is instant", |_| {
        vec![base("InstantManaLeech", 100.0).tag(cond("{Hand}Attack"))]
    }),
    ("life leech from melee damage is instant", |_| {
        vec![base("InstantLifeLeech", 100.0).flags(MF::MELEE)]
    }),
    (
        "gain life from leech instantly from hits with this weapon",
        |_| {
            vec![
                base("InstantLifeLeech", 100.0)
                    .tag(cond("{Hand}Attack"))
                    .tag(skill_type(ATTACK)),
            ]
        },
    ),
    (
        "(%d+)%% of leech from hits with this weapon is instant per enemy power",
        |c| {
            vec![
                base("InstantLifeLeech", c.num(1))
                    .flags(MF::HIT)
                    .tag(cond("{Hand}Attack"))
                    .tag(skill_type(ATTACK))
                    .tag(mult("EnemyPower")),
                base("InstantManaLeech", c.num(1))
                    .flags(MF::HIT)
                    .tag(cond("{Hand}Attack"))
                    .tag(skill_type(ATTACK))
                    .tag(mult("EnemyPower")),
                base("InstantEnergyShieldLeech", c.num(1))
                    .flags(MF::HIT)
                    .tag(cond("{Hand}Attack"))
                    .tag(skill_type(ATTACK))
                    .tag(mult("EnemyPower")),
            ]
        },
    ),
    ("instant recovery", |_| {
        vec![base("FlaskInstantRecovery", 100.0)]
    }),
    ("(%d+)%% of recovery applied instantly", |c| {
        vec![base("FlaskInstantRecovery", c.num(1))]
    }),
    ("instant recovery when on low life", |_| {
        vec![base("FlaskLowLifeInstantRecovery", 100.0)]
    }),
    (
        "life flasks used while on low life apply recovery instantly",
        |_| vec![base("LifeFlaskInstantRecovery", 100.0).tag(cond("LowLife"))],
    ),
    (
        "mana flasks used while on low mana apply recovery instantly",
        |_| vec![base("ManaFlaskInstantRecovery", 100.0).tag(cond("LowMana"))],
    ),
    ("has no attribute requirements", |_| {
        vec![flag("NoAttributeRequirements")]
    }),
    (
        "trigger a socketed spell when you attack with this weapon",
        |_| vec![unique_support("SupportTriggerSpellOnAttack", 1.0)],
    ),
    // Misc
    ("can't use chest armour", |_| {
        vec![disabled_slot("Body Armour")]
    }),
    ("can't use helmets?", |_| vec![disabled_slot("Helmet")]),
    ("can't use other rings", |_| {
        vec![
            disabled_slot("Ring 2").tag(slot_number(1)),
            disabled_slot("Ring 1").tag(slot_number(2)),
        ]
    }),
    ("uses both hand slots", |_| {
        vec![
            disabled_slot("Weapon 2").tag(slot_number(1)),
            disabled_slot("Weapon 1").tag(slot_number(2)),
        ]
    }),
    ("can't use flask in fifth slot", |_| {
        vec![list(
            "CanNotUseItem",
            &[
                ("slotName", ModValue::from("Flask 5")),
                ("excludeItemType", ModValue::from("Tincture")),
            ],
        )]
    }),
];
