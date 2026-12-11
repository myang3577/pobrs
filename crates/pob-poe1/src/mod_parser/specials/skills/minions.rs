//! Minions of any kind.

use pob_core::mod_db::ModFlags as MF;

use crate::mod_parser::modifier::{
    ModFields, base, flag, inc, minion, more, over, skill_mod, text_list,
};
use crate::mod_parser::skill_type::{GOLEM, HERALD};
use crate::mod_parser::specials::Special;
use crate::mod_parser::specials::effects::converted;
use crate::mod_parser::tag::{
    TagFields, actor_cond, any_cond, cond, global_unscalable, mult, not_cond, per_stat,
    percent_stat, skill, skill_exact, skill_type, stat_at_least,
};
use crate::mod_parser::text::title;

pub(super) static MINIONS: &[Special] = &[
    // Minions
    ("your strength is added to your minions", |_| {
        vec![base("StrengthAddedToMinions", 100.0)]
    }),
    ("half of your strength is added to your minions", |_| {
        vec![base("StrengthAddedToMinions", 50.0)]
    }),
    (
        "minions gain added resistances equal to (%d+)%% of your resistances",
        |c| vec![base("ResistanceAddedToMinions", c.num(1))],
    ),
    ("minions' accuracy rating is equal to yours", |_| {
        vec![flag("MinionAccuracyEqualsAccuracy")]
    }),
    (
        "your minions gain your chance to suppress spell damage",
        |_| vec![flag("MinionsGainYourSpellSuppressionChance")],
    ),
    (
        "your minions have no armour or maximum energy shield",
        |_| {
            vec![
                minion(over("Armour", 0.0)),
                minion(over("EnergyShield", 0.0)),
            ]
        },
    ),
    ("minions poison enemies on hit", |_| {
        vec![minion(base("PoisonChance", 100.0))]
    }),
    (
        "minions have (%d+)%% chance to poison enemies on hit",
        |c| vec![minion(base("PoisonChance", c.num(1)))],
    ),
    (
        "(%d+)%% increased minion damage if you have hit recently",
        |c| vec![minion(inc("Damage", c.num(1))).tag(cond("HitRecently"))],
    ),
    ("minions created recently have onslaught", |_| {
        vec![minion(flag("Condition:Onslaught")).tag(cond("MinionsCreatedRecently"))]
    }),
    (
        "minions deal (%d+)%% increased damage if you've hit recently",
        |c| vec![minion(inc("Damage", c.num(1))).tag(cond("HitRecently"))],
    ),
    (
        "(%d+)%% increased minion damage if you've used a minion skill recently",
        |c| vec![minion(inc("Damage", c.num(1))).tag(cond("UsedMinionSkillRecently"))],
    ),
    (
        "minions deal (%d+)%% increased damage if you have warcried recently",
        |c| {
            vec![minion(
                inc("Damage", c.num(1)).tag(actor_cond("parent", "UsedWarcryRecently")),
            )]
        },
    ),
    (
        "minions deal (%d+)%% increased damage if you've used a minion skill recently",
        |c| vec![minion(inc("Damage", c.num(1))).tag(cond("UsedMinionSkillRecently"))],
    ),
    (
        "minions have (%d+)%% increased movement speed if you've used a minion skill recently",
        |c| vec![minion(inc("MovementSpeed", c.num(1))).tag(cond("UsedMinionSkillRecently"))],
    ),
    (
        "minions deal (%d+)%% more damage while they are on low life",
        |c| vec![minion(more("Damage", c.num(1)).tag(cond("LowLife")))],
    ),
    (
        "minions have (%d+)%% increased attack and cast speed if you or your minions have killed recently",
        |c| {
            vec![
                minion(inc("Speed", c.num(1)))
                    .tag(any_cond(&["KilledRecently", "MinionsKilledRecently"])),
            ]
        },
    ),
    (
        "(%d+)%% increased minion attack speed per (%d+) dexterity",
        |c| {
            vec![
                minion(inc("Speed", c.num(1)).flags(MF::ATTACK)).tag(per_stat("Dex").div(c.num(2))),
            ]
        },
    ),
    (
        "(%d+)%% increased minion movement speed per (%d+) dexterity",
        |c| vec![minion(inc("MovementSpeed", c.num(1))).tag(per_stat("Dex").div(c.num(2)))],
    ),
    (
        "minions deal (%d+)%% increased damage per (%d+) dexterity",
        |c| vec![minion(inc("Damage", c.num(1))).tag(per_stat("Dex").div(c.num(2)))],
    ),
    (
        "minions have (%d+)%% chance to deal double damage while they are on full life",
        |c| {
            vec![minion(
                base("DoubleDamageChance", c.num(1)).tag(cond("FullLife")),
            )]
        },
    ),
    (
        "minions have (%d+)%% chance to deal double damage per fortification on you",
        |c| {
            vec![minion(
                base("DoubleDamageChance", c.num(1))
                    .tag(per_stat("FortificationStacks").actor("parent")),
            )]
        },
    ),
    (
        "(%d+)%% increased golem damage for each type of golem you have summoned",
        |c| {
            vec![
                minion(inc("Damage", c.num(1)).tag(actor_cond("parent", "HavePhysicalGolem")))
                    .tag(skill_type(GOLEM)),
                minion(inc("Damage", c.num(1)).tag(actor_cond("parent", "HaveLightningGolem")))
                    .tag(skill_type(GOLEM)),
                minion(inc("Damage", c.num(1)).tag(actor_cond("parent", "HaveColdGolem")))
                    .tag(skill_type(GOLEM)),
                minion(inc("Damage", c.num(1)).tag(actor_cond("parent", "HaveFireGolem")))
                    .tag(skill_type(GOLEM)),
                minion(inc("Damage", c.num(1)).tag(actor_cond("parent", "HaveChaosGolem")))
                    .tag(skill_type(GOLEM)),
                minion(inc("Damage", c.num(1)).tag(actor_cond("parent", "HaveCarrionGolem")))
                    .tag(skill_type(GOLEM)),
            ]
        },
    ),
    ("can summon up to (%d) additional golems? at a time", |c| {
        vec![base("ActiveGolemLimit", c.num(1))]
    }),
    (
        "minions convert (%d+)%% of (.+) damage to (.+) damage",
        |c| vec![minion(converted(c.text(2), c.text(3), c.num(1)))],
    ),
    ("summoned skeletons have avatar of fire", |_| {
        vec![minion(text_list("Keystone", "Avatar of Fire")).tag(skill("Summon Skeletons"))]
    }),
    (
        "summoned skeletons take ([%d%.]+)%% of their maximum life per second as fire damage",
        |c| {
            vec![
                minion(base("FireDegen", 1.0).tag(percent_stat("Life", c.num(1))))
                    .tag(skill("Summon Skeletons")),
            ]
        },
    ),
    (
        "summoned skeletons have (%d+)%% chance to wither enemies for (%d+) seconds on hit",
        |_| vec![skill_mod(flag("Condition:CanWither")).tag(skill("Summon Skeletons"))],
    ),
    (
        "minions convert (%d+)%% of (.+) damage to (.+) damage per (.+) socket",
        |c| {
            vec![
                minion(converted(c.text(2), c.text(3), c.num(1)))
                    .tag(mult(&format!("{}SocketIn{{SlotName}}", title(c.text(4))))),
            ]
        },
    ),
    (
        "minions convert (%d+)%% of (.+) damage to (.+) damage per socketed (%a+) gem",
        |c| {
            vec![
                minion(converted(c.text(2), c.text(3), c.num(1))).tag(mult(&format!(
                    "Socketed{}GemsIn{{SlotName}}",
                    title(c.text(4))
                ))),
            ]
        },
    ),
    (
        "minions have a (%d+)%% chance to impale on hit with attacks",
        |c| vec![minion(base("ImpaleChance", c.num(1)))],
    ),
    (
        "minions have (%d+)%% chance to impale on attack hit per socketed ghastly eye jewel",
        |c| vec![minion(base("ImpaleChance", c.num(1))).tag(mult("GhastlyEyeJewelIn{SlotName}"))],
    ),
    ("minions from herald skills deal (%d+)%% more damage", |c| {
        vec![minion(more("Damage", c.num(1))).tag(skill_type(HERALD))]
    }),
    (
        "minions have (%d+)%% increased movement speed for each herald affecting you",
        |c| {
            vec![minion(
                inc("MovementSpeed", c.num(1)).tag(mult("Herald").actor("parent")),
            )]
        },
    ),
    (
        "minions deal (%d+)%% increased damage while you are affected by a herald",
        |c| {
            vec![minion(
                inc("Damage", c.num(1)).tag(actor_cond("parent", "AffectedByHerald")),
            )]
        },
    ),
    (
        "summoned skeleton warriors a?n?d? ?s?o?l?d?i?e?r?s? ?wield a? ?c?o?p?y? ?o?f? ?this weapon while in your main hand",
        |_| Vec::new(),
    ),
    // just make the mod blue, handled in CalcSetup
    ("each summoned phantasm grants you phantasmal might", |_| {
        vec![flag("Condition:PhantasmalMight")]
    }),
    (
        "minions have (%d+)%% increased critical strike chance per maximum power charge you have",
        |c| {
            vec![minion(
                inc("CritChance", c.num(1)).tag(mult("PowerChargeMax").actor("parent")),
            )]
        },
    ),
    (
        "minions' base attack critical strike chance is equal to the critical strike chance of your main hand weapon",
        |_| {
            vec![minion(
                flag("AttackCritIsEqualToParentMainHand").flags(MF::ATTACK),
            )]
        },
    ),
    (
        "non%-spectre minions' base attack time is equal to the attack time of your main hand weapon",
        |_| vec![flag("NonSpectreMinionsUseParentMainHandAttackTime")],
    ),
    (
        "minions can hear the whispers for 5 seconds after they deal a critical strike",
        |_| {
            vec![
                skill_mod(
                    inc("Speed", 50.0)
                        .tag(global_unscalable())
                        .tag(not_cond("NeverCrit")),
                ),
                skill_mod(
                    inc("Damage", 50.0)
                        .tag(global_unscalable())
                        .tag(not_cond("NeverCrit")),
                ),
                skill_mod(
                    base("ChaosDegen", 1.0)
                        .tag(percent_stat("Life", 20.0))
                        .tag(global_unscalable())
                        .tag(not_cond("NeverCrit")),
                ),
            ]
        },
    ),
    (
        "chaos damage t?a?k?e?n? ?does not bypass minions' energy shield",
        |_| vec![minion(flag("ChaosNotBypassEnergyShield"))],
    ),
    (
        "while minions have energy shield, their hits ignore monster elemental resistances",
        |_| {
            vec![minion(
                flag("IgnoreElementalResistances").tag(stat_at_least("EnergyShield", 1.0)),
            )]
        },
    ),
    (
        "summoned arbalists' projectiles pierce (%d+) additional targets",
        |c| vec![minion(base("PierceCount", c.num(1))).tag(skill_exact("Summon Arbalists"))],
    ),
    ("summoned arbalists' projectiles fork", |_| {
        vec![
            minion(flag("ForkOnce")).tag(skill_exact("Summon Arbalists")),
            minion(base("ForkCountMax", 1.0)).tag(skill_exact("Summon Arbalists")),
        ]
    }),
    ("summoned arbalists' projectiles chain %+(%d+) times", |c| {
        vec![minion(base("ChainCountMax", c.num(1))).tag(skill_exact("Summon Arbalists"))]
    }),
];
