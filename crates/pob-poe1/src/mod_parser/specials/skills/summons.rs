//! Minions of one kind.

use pob_core::mod_db::{ItemConditionTag, Mod, ModTag};

use crate::mod_parser::modifier::{ModFields, base, flag, inc, minion, more, over, text_list};
use crate::mod_parser::skill_type::{COLD, FIRE, GOLEM, LIGHTNING};
use crate::mod_parser::specials::Special;
use crate::mod_parser::specials::effects::{converted, deal_only};
use crate::mod_parser::tag::{
    TagFields, actor_cond, any_skill_type, cond, mult_at_least, percent_stat, skill, skill_exact,
    skill_type,
};
use crate::mod_parser::text::title;

use crate::mod_parser::scan::Captures;
pub(super) static SUMMONS: &[Special] = &[
    ("%+(%d) to maximum number of sentinels of purity", |c| {
        vec![base("ActiveSentinelOfPurityLimit", c.num(1))]
    }),
    (
        "if you have 3 primordial jewels, can summon up to (%d) additional golems? at a time",
        |c| vec![base("ActiveGolemLimit", c.num(1)).tag(mult_at_least("PrimordialItem", 3.0))],
    ),
    (
        "golems regenerate (%d)%% of their maximum life per second",
        |c| vec![minion(base("LifeRegenPercent", c.num(1))).tag(skill_type(GOLEM))],
    ),
    (
        "summoned golems regenerate (%d)%% of their life per second",
        |c| vec![minion(base("LifeRegenPercent", c.num(1))).tag(skill_type(GOLEM))],
    ),
    (
        "summoned carrion golems impale on hit if you have the same number of them as summoned chaos golems",
        |_| {
            vec![
                minion(
                    base("ImpaleChance", 100.0)
                        .tag(actor_cond("parent", "CarrionEqualChaosGolem"))
                        .tag(actor_cond("parent", "HaveChaosGolem")),
                )
                .tag(skill("Summon Carrion Golem")),
            ]
        },
    ),
    (
        "summoned chaos golems impale on hit if you have the same number of them as summoned stone golems",
        |_| {
            vec![
                minion(
                    base("ImpaleChance", 100.0)
                        .tag(actor_cond("parent", "ChaosEqualStoneGolem"))
                        .tag(actor_cond("parent", "HavePhysicalGolem")),
                )
                .tag(skill("Summon Chaos Golem")),
            ]
        },
    ),
    (
        "summoned stone golems impale on hit if you have the same number of them as summoned carrion golems",
        |_| {
            vec![
                minion(
                    base("ImpaleChance", 100.0)
                        .tag(actor_cond("parent", "StoneEqualCarrionGolem"))
                        .tag(actor_cond("parent", "HaveCarrionGolem")),
                )
                .tag(skill("Summon Stone Golem")),
            ]
        },
    ),
    (
        "maximum life of summoned elemental golems is doubled",
        |_| {
            vec![
                minion(more("Life", 100.0))
                    .tag(skill_type(GOLEM))
                    .tag(any_skill_type(&[LIGHTNING, COLD, FIRE])),
            ]
        },
    ),
    (
        "golems summoned in the past 8 seconds deal (%d+)%% increased damage",
        |c| {
            vec![
                minion(
                    inc("Damage", c.num(1)).tag(actor_cond("parent", "SummonedGolemInPast8Sec")),
                )
                .tag(skill_type(GOLEM)),
            ]
        },
    ),
    (
        "raised zombies and spectres gain adrenaline for 8 seconds when raised",
        |_| {
            vec![
                minion(flag("Condition:Adrenaline"))
                    .tag(cond("SummonedSpectreInPast8Sec"))
                    .tag(skill("Raise Spectre")),
                minion(flag("Condition:Adrenaline"))
                    .tag(cond("SummonedZombieInPast8Sec"))
                    .tag(skill("Raise Zombie")),
            ]
        },
    ),
    ("raised spectres fire (%d+) additional projectiles", |c| {
        vec![minion(base("ProjectileCount", c.num(1))).tag(skill("Raise Spectre"))]
    }),
    (
        "gain onslaught for 10 seconds when you cast socketed golem skill",
        |_| vec![flag("Condition:Onslaught").tag(cond("SummonedGolemInPast10Sec"))],
    ),
    (
        "s?u?m?m?o?n?e?d? ?raging spirits' hits always ignite",
        |_| vec![minion(base("EnemyIgniteChance", 100.0)).tag(skill("Summon Raging Spirit"))],
    ),
    ("raised zombies have avatar of fire", |_| {
        vec![minion(text_list("Keystone", "Avatar of Fire")).tag(skill("Raise Zombie"))]
    }),
    (
        "raised zombies take ([%d%.]+)%% of their maximum life per second as fire damage",
        |c| {
            vec![
                minion(base("FireDegen", 1.0).tag(percent_stat("Life", c.num(1))))
                    .tag(skill("Raise Zombie")),
            ]
        },
    ),
    ("maximum number of summoned raging spirits is (%d+)", |c| {
        vec![over("ActiveRagingSpiritLimit", c.num(1))]
    }),
    ("maximum number of summoned phantasms is (%d+)", |c| {
        vec![over("ActivePhantasmLimit", c.num(1))]
    }),
    (
        "summoned raging spirits have diamond shrine and massive shrine buffs",
        |_| {
            vec![
                minion(flag("Condition:DiamondShrine")).tag(skill("Summon Raging Spirit")),
                minion(flag("Condition:MassiveShrine")).tag(skill("Summon Raging Spirit")),
            ]
        },
    ),
    (
        "summoned phantasms have diamond shrine and massive shrine buffs",
        |_| {
            vec![
                minion(flag("Condition:DiamondShrine")).tag(skill_exact("Summon Phantasm")),
                minion(flag("Condition:MassiveShrine")).tag(skill_exact("Summon Phantasm")),
            ]
        },
    ),
    ("minions deal no non%-(%a+) damage", |c| {
        deal_only(c.text(1), true)
    }),
    (
        "summoned skeletons have (%d+)%% of physical damage converted to chaos damage",
        |c| {
            vec![
                minion(base("PhysicalDamageConvertToChaos", c.num(1)))
                    .tag(skill("Summon Skeletons")),
            ]
        },
    ),
    (
        "summoned skeletons gain added chaos damage equal to (%d+)%% of maximum energy shield on your equipped shield",
        skeleton_damage_from_shield,
    ),
    (
        "skeletons gain added chaos damage equal to (%d+)%% of maximum energy shield on your equipped shield",
        skeleton_damage_from_shield,
    ),
    (
        "minions have (%d+)%% increased attack and cast speed while you are affected by a herald",
        |c| {
            vec![minion(
                inc("Speed", c.num(1)).tag(actor_cond("parent", "AffectedByHerald")),
            )]
        },
    ),
    ("minions have unholy might", |_| {
        vec![
            minion(flag("Condition:UnholyMight")),
            minion(flag("Condition:CanWither")),
        ]
    }),
    (
        "summoned skeleton warriors a?n?d? ?s?o?l?d?i?e?r?s? ?deal triple damage with this weapon if you've hit with this weapon recently",
        |_| {
            vec![
                minion(
                    base("TripleDamageChance", 100.0)
                        .tag(actor_cond("parent", "HitRecentlyWithWeapon")),
                )
                .tag(skill_exact("Summon Skeletons"))
                .tag(ModTag::ItemCondition(ItemConditionTag {
                    item_slot: "Weapon 1".to_owned(),
                    name_cond: Some("The Iron Mass, Gladius".to_owned()),
                    ..ItemConditionTag::default()
                })),
            ]
        },
    ),
    (
        "summoned arbalists have (%d+)%% chance to inflict (.+) exposure on hit",
        |c| {
            vec![
                base(&format!("{}ExposureChance", title(c.text(2))), c.num(1))
                    .tag(skill_exact("Summon Arbalists")),
            ]
        },
    ),
    (
        "summoned arbalists convert (%d+)%% of (.+) damage to (.+) damage",
        |c| {
            vec![
                minion(converted(c.text(2), c.text(3), c.num(1)))
                    .tag(skill_exact("Summon Arbalists")),
            ]
        },
    ),
    (
        "summoned arbalists have (%d+)%% chance to freeze, shock, and ignite",
        |c| {
            vec![
                minion(base("EnemyFreezeChance", c.num(1))).tag(skill_exact("Summon Arbalists")),
                minion(base("EnemyShockChance", c.num(1))).tag(skill_exact("Summon Arbalists")),
                minion(base("EnemyIgniteChance", c.num(1))).tag(skill_exact("Summon Arbalists")),
            ]
        },
    ),
    (
        "skeleton warriors are permanent minions and follow you",
        |_| vec![flag("RaisedSkeletonPermanentDuration").tag(skill_exact("Summon Skeletons"))],
    ),
    // typo never existed except in some items generated by PoB
    (
        "summoned skeleton warriors are permanent and follow you",
        |_| vec![flag("RaisedSkeletonPermanentDuration").tag(skill_exact("Summon Skeletons"))],
    ),
    ("your blink and mirror arrow clones use your gloves", |_| {
        vec![flag("BlinkAndMirrorUseGloves")]
    }),
];

fn skeleton_damage_from_shield(c: &Captures) -> Vec<Mod> {
    vec![
        minion(
            base("ChaosMin", 1.0)
                .tag(percent_stat("EnergyShieldOnWeapon 2", c.num(1)).actor("parent")),
        ),
        minion(
            base("ChaosMax", 1.0)
                .tag(percent_stat("EnergyShieldOnWeapon 2", c.num(1)).actor("parent")),
        ),
    ]
}
