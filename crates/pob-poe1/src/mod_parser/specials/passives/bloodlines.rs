//! Lines of the bloodline Ascendancies.

use pob_core::mod_db::ModFlags as MF;

use crate::mod_parser::modifier::{ModFields, base, enemy, flag, inc, max, minion, more};
use crate::mod_parser::skill_type::HERALD;
use crate::mod_parser::specials::Special;
use crate::mod_parser::specials::effects::disabled_slot;
use crate::mod_parser::tag::{
    TagFields, cond, global_unscalable, mult_at_least, mult_at_most, per_stat, percent_stat,
    skill_type, stat_at_least_stat,
};

pub(super) static BLOODLINES: &[Special] = &[
    // Ritualist Bloodline
    ("unaffected by bleeding", |_| {
        vec![more("SelfBleedEffect", -100.0)]
    }),
    ("unaffected by poison", |_| {
        vec![more("SelfPoisonEffect", -100.0)]
    }),
    ("can't use amulets", |_| vec![disabled_slot("Amulet")]),
    ("can't use belts", |_| vec![disabled_slot("Belt")]),
    ("%+1 ring slot", |_| vec![flag("AdditionalRingSlot")]),
    ("utility flasks are disabled", |_| {
        vec![flag("UtilityFlasksDoNotApplyToPlayer")]
    }),
    // Abyssal Bloodline
    (
        "totems have (%d+)%% more life per maximum number of summoned totems",
        |c| vec![more("TotemLife", c.num(1)).tag(per_stat("ActiveTotemLimit"))],
    ),
    (
        "while you have at least (%d+) hypnotic eye jewels socketed: arcane surge also grants (%d+)%% of damage taken recouped as mana to you arcane surge also grants (%d+)%% increased mana cost efficiency to you",
        |c| {
            vec![
                base("ArcaneSurgeAlsoManaRecoup", c.num(2))
                    .tag(mult_at_least("HypnoticEyeJewel", c.num(1))),
                inc("ArcaneSurgeAlsoManaCostEfficiency", c.num(3))
                    .tag(mult_at_least("HypnoticEyeJewel", c.num(1))),
            ]
        },
    ),
    (
        "while you have at least (%d+) ghastly eye jewels socketed: unholy might you grant also causes target's damage to penetrate (%d+)%% chaos resistance unholy might you grant also applies (%d+)%% increased effect of withered",
        |c| {
            vec![
                base("UnholyMightAlsoChaosPenetration", c.num(2))
                    .tag(mult_at_least("GhastlyEyeJewel", c.num(1))),
                inc("UnholyMightAlsoWitherEffect", c.num(3))
                    .tag(mult_at_least("GhastlyEyeJewel", c.num(1))),
            ]
        },
    ),
    (
        "while you have at least (%d+) searching eye jewels socketed: targets affected by maim you inflict cannot deal critical strikes maim you inflict causes hits against the target to have (%d+)%% more critical strike chance",
        |c| {
            vec![
                enemy(flag("NeverCrit").tag(cond("Maimed")))
                    .tag(mult_at_least("SearchingEyeJewel", c.num(1))),
                enemy(more("SelfCritChance", c.num(2)).tag(cond("Maimed")))
                    .tag(mult_at_least("SearchingEyeJewel", c.num(1))),
            ]
        },
    ),
    (
        "while you have at least (%d+) murderous eye jewels socketed: intimidate you inflict applies an extra %+(%d+)%% increased attack damage taken intimidate you inflict causes targets to deal (%d+)%% less damage",
        |c| {
            vec![
                enemy(
                    inc("DamageTaken", c.num(2))
                        .flags(MF::ATTACK)
                        .tag(cond("Intimidated")),
                )
                .tag(mult_at_least("MurderousEyeJewel", c.num(1))),
                enemy(more("Damage", -c.num(3)).tag(cond("Intimidated")))
                    .tag(mult_at_least("MurderousEyeJewel", c.num(1))),
            ]
        },
    ),
    // Aul Bloodline
    (
        "action speed cannot be modified to below base value if you have equipped boots with no socketed gems",
        |_| {
            vec![
                max("MinimumActionSpeed", 100.0)
                    .tag(global_unscalable())
                    .tag(mult_at_most("SocketedGemsInBoots", 0.0))
                    .tag(cond("UsingBoots")),
            ]
        },
    ),
    (
        "cannot be stunned if you have an equipped helmet with no socketed gems",
        |_| {
            vec![
                flag("StunImmune")
                    .tag(mult_at_most("SocketedGemsInHelmet", 0.0))
                    .tag(cond("UsingHelmet")),
            ]
        },
    ),
    (
        "elemental ailments cannot be inflicted on you if you have an equipped body armour with no socketed gems",
        |_| {
            vec![
                flag("ElementalAilmentImmune")
                    .tag(mult_at_most("SocketedGemsInBody Armour", 0.0))
                    .tag(cond("UsingBody Armour")),
            ]
        },
    ),
    (
        "take no extra damage from critical strikes if you have equipped gloves with no socketed gems",
        |_| {
            vec![
                base("ReduceCritExtraDamage", 100.0)
                    .tag(global_unscalable())
                    .tag(mult_at_most("SocketedGemsInGloves", 0.0))
                    .tag(cond("UsingGloves")),
            ]
        },
    ),
    // Delirious Bloodline
    (
        "while affected by glorious madness, inflict mania on nearby enemies every second",
        |_| {
            vec![
                flag("Condition:CanInflictMania").tag(cond("AffectedByGloriousMadness")),
                enemy(flag("Condition:AfflictedByMania")).tag(cond("AffectedByGloriousMadness")),
            ]
        },
    ),
    // Lycia Bloodline
    (
        "herald skills have (%d+)%% more buff effect for every (%d+)%% of maximum mana they reserve",
        |c| {
            vec![
                more("BuffEffect", c.num(1))
                    .tag(per_stat("ManaReservedPercent").div(c.num(2)))
                    .tag(skill_type(HERALD)),
            ]
        },
    ),
    (
        "herald skills and minions from herald skills deal (%d+)%% more damage for every (%d+)%% of maximum life those skills reserve",
        |c| {
            vec![
                minion(
                    more("Damage", c.num(1)).tag(
                        per_stat("LifeReservedPercent")
                            .actor("parent")
                            .div(c.num(2)),
                    ),
                )
                .tag(skill_type(HERALD)),
                more("Damage", c.num(1))
                    .tag(per_stat("LifeReservedPercent").div(c.num(2)))
                    .tag(skill_type(HERALD)),
            ]
        },
    ),
    // Oshabi Bloodline
    (
        "unsealed spells gain (%d+)%% more damage each time their effects reoccur",
        |c| vec![more("MaxSealDamage", c.num(1))],
    ),
    (
        "skills gain added chaos damage equal to (%d+)%% of life cost, if life cost is not higher than the maximum you could spend",
        |c| {
            vec![
                base("ChaosMin", 1.0)
                    .tag(percent_stat("LifeCost", c.num(1)).floor())
                    .tag(stat_at_least_stat("LifeUnreserved", "LifeCost")),
                base("ChaosMax", 1.0)
                    .tag(percent_stat("LifeCost", c.num(1)).floor())
                    .tag(stat_at_least_stat("LifeUnreserved", "LifeCost")),
            ]
        },
    ),
    (
        "lose all rage on reaching maximum rage and gain wild savagery for 1 second per 10 rage lost this way",
        |_| vec![flag("WildSavagery")],
    ),
    // Velka Bloodline
    ("inflict barnacles on nearby enemies every second", |_| {
        vec![flag("CanInflictBarnacles")]
    }),
    ("drop brine ground while moving, lasting 4 seconds", |_| {
        vec![flag("CanCreateBrineGround")]
    }),
];
