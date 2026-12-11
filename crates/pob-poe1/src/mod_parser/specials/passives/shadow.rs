//! Lines of the Assassin, the Saboteur, and the Trickster.

use pob_core::mod_db::{KeywordFlags as KF, ModFlags as MF};

use crate::mod_parser::modifier::{ModFields, base, enemy, flag, inc, max, more};
use crate::mod_parser::skill_type::MARK;
use crate::mod_parser::specials::Special;
use crate::mod_parser::tag::{cond, mult_at_least, per_stat, skill_type};

pub(super) static SHADOW: &[Special] = &[
    // Assassin
    (
        "poison you inflict with critical strikes deals (%d+)%% more damage",
        |c| {
            vec![
                more("Damage", c.num(1))
                    .keywords(KF::POISON)
                    .tag(cond("CriticalStrike")),
            ]
        },
    ),
    ("(%d+)%% chance to gain elusive on critical strike", |_| {
        vec![flag("Condition:CanBeElusive")]
    }),
    (
        "(%d+)%% more damage while there is at most one rare or unique enemy nearby",
        |c| vec![more("Damage", c.num(1)).tag(cond("AtMostOneNearbyRareOrUniqueEnemy"))],
    ),
    (
        "(%d+)%% reduced damage taken while there are at least two rare or unique enemies nearby",
        |c| {
            vec![inc("DamageTaken", -c.num(1)).tag(mult_at_least("NearbyRareOrUniqueEnemies", 2.0))]
        },
    ),
    // Legacy variant pre-3.26
    (
        "(%d+)%% less damage taken while there are at least two rare or unique enemies nearby",
        |c| {
            vec![
                more("DamageTaken", -c.num(1)).tag(mult_at_least("NearbyRareOrUniqueEnemies", 2.0)),
            ]
        },
    ),
    (
        "you take no extra damage from critical strikes while elusive",
        |_| vec![base("ReduceCritExtraDamage", 100.0).tag(cond("Elusive"))],
    ),
    ("mark skills cost no mana", |_| {
        vec![more("ManaCost", -100.0).tag(skill_type(MARK))]
    }),
    // Saboteur
    (
        "hits have (%d+)%% chance to deal (%d+)%% more area damage",
        |c| vec![more("Damage", c.num(1) * c.num(2) / 100.0).flags(MF::AREA | MF::HIT)],
    ),
    ("immun[ei]t?y? to ignite and shock", |_| {
        vec![flag("IgniteImmune"), flag("ShockImmune")]
    }),
    ("you gain (%d+)%% increased damage for each trap", |c| {
        vec![inc("Damage", c.num(1)).tag(per_stat("ActiveTrapLimit"))]
    }),
    (
        "you gain (%d+)%% increased area of effect for each mine",
        |c| vec![inc("AreaOfEffect", c.num(1)).tag(per_stat("ActiveMineLimit"))],
    ),
    (
        "triggers level (%d+) summon triggerbots when allocated",
        |_| vec![flag("HaveTriggerBots")],
    ),
    // Trickster
    (
        "(%d+)%% chance to gain (%d+)%% of non%-chaos damage with hits as extra chaos damage",
        |c| {
            vec![base(
                "NonChaosDamageGainAsChaos",
                c.num(1) / 100.0 * c.num(2),
            )]
        },
    ),
    ("movement skills cost no mana", |_| {
        vec![more("ManaCost", -100.0).keywords(KF::MOVEMENT)]
    }),
    ("cannot be stunned while you have ghost shrouds", |_| {
        vec![flag("StunImmune").tag(mult_at_least("GhostShroud", 1.0))]
    }),
    ("your action speed is at least (%d+)%% of base value", |c| {
        vec![max("MinimumActionSpeed", c.num(1))]
    }),
    (
        "nearby enemy monsters' action speed is at most (%d+)%% of base value",
        |c| vec![enemy(max("MaximumActionSpeedReduction", 100.0 - c.num(1)))],
    ),
    (
        "prevent %+(%d+)%% of suppressed spell damage while on full energy shield",
        |c| vec![base("SpellSuppressionEffect", c.num(1)).tag(cond("FullEnergyShield"))],
    ),
    (
        "energy shield leech effects are not removed when energy shield is filled",
        |_| vec![flag("CanLeechEnergyShieldOnFullEnergyShield")],
    ),
    (
        "take (%d+)%% less damage from hits for (%d+) seconds",
        |c| {
            vec![
                more("DamageTakenWhenHit", -c.num(1)).tag(cond("HeartstopperHIT")),
                more("DamageTakenWhenHit", -c.num(1) * c.num(2) / 10.0)
                    .tag(cond("HeartstopperAVERAGE")),
            ]
        },
    ),
    (
        "take (%d+)%% less damage over time for (%d+) seconds",
        |c| {
            vec![
                more("DamageTakenOverTime", -c.num(1)).tag(cond("HeartstopperDOT")),
                more("DamageTakenOverTime", -c.num(1) * c.num(2) / 10.0)
                    .tag(cond("HeartstopperAVERAGE")),
            ]
        },
    ),
];
