//! Warcries, rage, and exerted attacks.

use pob_core::mod_db::KeywordFlags as KF;

use crate::mod_parser::modifier::{ModFields, aura, base, enemy, flag, inc, more, over};
use crate::mod_parser::skill_type::{INSTANT, STANCE, TRIGGERED};
use crate::mod_parser::specials::Special;
use crate::mod_parser::tag::{
    TagFields, any_cond, cond, global_limit, not_skill_type, per_stat, percent_stat, skill_type,
};

pub(super) static WARCRIES: &[Special] = &[
    (
        "if you've warcried recently, you and nearby allies have (%d+)%% increased attack, cast and movement speed",
        |c| {
            vec![
                aura(inc("Speed", c.num(1))).tag(cond("UsedWarcryRecently")),
                aura(inc("MovementSpeed", c.num(1))).tag(cond("UsedWarcryRecently")),
            ]
        },
    ),
    ("(%d+)%% increased movement speed while on full life", |c| {
        vec![inc("MovementSpeed", c.num(1)).tag(cond("FullLife"))]
    }),
    (
        "when you warcry, you and nearby allies gain onslaught for 4 seconds",
        |_| vec![aura(flag("Onslaught")).tag(cond("UsedWarcryRecently"))],
    ),
    (
        "warcries grant arcane surge to you and allies, with (%d+)%% increased effect per (%d+) power, up to (%d+)%%",
        |c| {
            vec![
                aura(flag("Condition:ArcaneSurge")).tag(cond("UsedWarcryRecently")),
                inc("ArcaneSurgeEffect", c.num(1))
                    .tag([
                        per_stat("WarcryPower").div(c.num(2)),
                        global_limit(c.num(3), "Brinerot Flag"),
                    ])
                    .tag(cond("UsedWarcryRecently")),
            ]
        },
    ),
    (
        "warcries count as having (%d+) additional nearby enemies",
        |c| vec![base("Multiplier:WarcryNearbyEnemies", c.num(1))],
    ),
    (
        "enemies taunted by your warcries take (%d+)%% increased damage",
        |c| {
            vec![
                enemy(inc("DamageTaken", c.num(1)).tag(cond("Taunted")))
                    .tag(cond("UsedWarcryRecently")),
            ]
        },
    ),
    ("warcries have minimum of (%d+) power", |_| {
        vec![flag("CryWolfMinimumPower")]
    }),
    ("warcries have infinite power", |_| {
        vec![flag("WarcryInfinitePower")]
    }),
    ("your warcries do not grant buffs or charges to you", |_| {
        vec![flag("CannotGainWarcryBuffs")]
    }),
    (
        "(%d+)%% chance to inflict corrosion on hit with attacks",
        |_| vec![flag("Condition:CanCorrode")],
    ),
    ("your warcries inflict hallowing flame", |_| {
        vec![flag("Condition:CanInflictHallowingFlame").tag(cond("UsedWarcryRecently"))]
    }),
    (
        "attacks with this weapon inflict hallowing flame on hit",
        |_| vec![flag("Condition:CanInflictHallowingFlame")],
    ),
    (
        "inflict hallowing flame on hit while on consecrated ground",
        |_| vec![flag("Condition:CanInflictHallowingFlame").tag(cond("OnConsecratedGround"))],
    ),
    ("inflict hallowing flame on melee hit", |_| {
        vec![flag("Condition:CanInflictHallowingFlame")]
    }),
    ("warcries exert (%d+) additional attacks?", |c| {
        vec![base("ExtraExertedAttacks", c.num(1))]
    }),
    ("battlemage's cry exerts (%d+) additional attack", |c| {
        vec![base("BattlemageExertedAttacks", c.num(1))]
    }),
    ("rallying cry exerts (%d+) additional attack", |c| {
        vec![base("RallyingExertedAttacks", c.num(1))]
    }),
    (
        "warcries have (%d+)%% chance to exert (%d+) additional attacks?",
        |c| vec![base("ExtraExertedAttacks", c.num(1) * c.num(2) / 100.0)],
    ),
    (
        "skills deal (%d+)%% more damage for each warcry exerting them",
        |c| vec![more("EchoesExertAverageIncrease", c.num(1))],
    ),
    (
        "gain %d+ rage on critical hit with attacks, no more than once every [%d%.]+ seconds",
        |_| vec![flag("Condition:CanGainRage")],
    ),
    ("gain %d+ rage on critical hit with attacks", |_| {
        vec![flag("Condition:CanGainRage")]
    }),
    ("warcry skills' cooldown time is (%d+) seconds", |c| {
        vec![over("CooldownRecovery", c.num(1)).keywords(KF::WARCRY)]
    }),
    (
        "non%-instant warcries you use yourself have no cooldown",
        |_| {
            vec![
                over("CooldownRecovery", 0.0)
                    .keywords(KF::WARCRY)
                    .tag([not_skill_type(INSTANT), not_skill_type(TRIGGERED)]),
            ]
        },
    ),
    (
        "non%-instant warcries ignore their cooldown when used",
        |_| {
            vec![
                over("CooldownRecovery", 0.0)
                    .keywords(KF::WARCRY)
                    .tag(not_skill_type(INSTANT)),
            ]
        },
    ),
    ("warcry skills have (%+%d+) seconds to cooldown", |c| {
        vec![base("CooldownRecovery", c.num(1)).keywords(KF::WARCRY)]
    }),
    ("(%d+)%% increased total power counted by warcries", |c| {
        vec![inc("WarcryPower", c.num(1))]
    }),
    ("warcries have a minimum of (%d+) power", |c| {
        vec![base("MinimumWarcryPower", c.num(1))]
    }),
    ("stance skills have (%+%d+) seconds to cooldown", |c| {
        vec![base("CooldownRecovery", c.num(1)).tag(skill_type(STANCE))]
    }),
    ("using warcries is instant", |_| vec![flag("InstantWarcry")]),
    (
        "attacks with axes or swords grant (%d+) rage on hit, no more than once every second",
        |_| vec![flag("Condition:CanGainRage").tag(any_cond(&["UsingAxe", "UsingSword"]))],
    ),
    (
        "regenerate (%d+) rage per second for every (%d+) life recovery per second from regeneration",
        |c| {
            vec![
                base("RageRegen", c.num(1))
                    .tag(percent_stat("LifeRegen", c.num(1) / c.num(2) * 100.0)),
                flag("Condition:CanGainRage"),
            ]
        },
    ),
    (
        "when you lose temporal chains you gain maximum rage",
        |_| vec![flag("Condition:CanGainRage")],
    ),
    (
        "with a murderous eye jewel socketed, melee attacks grant (%d+) rage on hit, no more than once every second",
        |_| vec![flag("Condition:CanGainRage").tag(cond("HaveMurderousEyeJewelIn{SlotName}"))],
    ),
    ("gain %d+ rage after spending a total of %d+ mana", |_| {
        vec![flag("Condition:CanGainRage")]
    }),
    ("rage grants cast speed instead of attack speed", |_| {
        vec![flag("Condition:RageCastSpeed")]
    }),
    ("rage grants spell damage instead of attack damage", |_| {
        vec![flag("Condition:RageSpellDamage")]
    }),
    ("inherent loss of rage is (%d+)%% slower", |c| {
        vec![inc("InherentRageLoss", -c.num(1))]
    }),
    ("inherent loss of rage is (%d+)%% faster", |c| {
        vec![inc("InherentRageLoss", c.num(1))]
    }),
    ("inherent rage loss starts (%d+) seconds? later", |c| {
        vec![base("InherentRageLossDelay", c.num(1))]
    }),
];
