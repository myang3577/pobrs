//! Traps, mines, and totems.

use pob_core::mod_db::{KeywordFlags as KF, Mod};

use crate::mod_parser::modifier::{ModFields, base, enemy, flag, inc};
use crate::mod_parser::scan::Captures;
use crate::mod_parser::specials::Special;
use crate::mod_parser::tag::{TagFields, cond, mult, per_stat, skill, skills};
use crate::mod_parser::text::title;

pub(super) static PLACED: &[Special] = &[
    // Traps, Mines
    (
        "traps and mines deal (%d+)%-(%d+) additional physical damage",
        trap_and_mine_physical,
    ),
    (
        "traps and mines deal (%d+) to (%d+) additional physical damage",
        trap_and_mine_physical,
    ),
    (
        "each mine applies (%d+)%% increased damage taken to enemies near it, up to (%d+)%%",
        |c| {
            vec![enemy(
                inc("DamageTaken", c.num(1))
                    .tag(mult("ActiveMineCount").limit(c.num(2) / c.num(1))),
            )]
        },
    ),
    (
        "each mine applies (%d+)%% reduced damage dealt to enemies near it, up to (%d+)%%",
        |c| {
            vec![enemy(
                inc("Damage", -c.num(1)).tag(mult("ActiveMineCount").limit(c.num(2) / c.num(1))),
            )]
        },
    ),
    (
        "stormblast, icicle and pyroclast mine have (%d+)%% increased aura effect",
        |c| {
            vec![inc("AuraEffect", c.num(1)).keywords(KF::MINE).tag(skills(&[
                "Stormblast Mine",
                "Icicle Mine",
                "Pyroclast Mine",
            ]))]
        },
    ),
    (
        "stormblast, icicle and pyroclast mine deal no damage",
        |_| {
            vec![flag("DealNoDamage").tag(skills(&[
                "Stormblast Mine",
                "Icicle Mine",
                "Pyroclast Mine",
            ]))]
        },
    ),
    (
        "can have up to (%d+) additional traps? placed at a time",
        |c| vec![base("ActiveTrapLimit", c.num(1))],
    ),
    ("can have (%d+) fewer traps placed at a time", |c| {
        vec![base("ActiveTrapLimit", -c.num(1))]
    }),
    (
        "can have up to (%d+) additional remote mines? placed at a time",
        |c| vec![base("ActiveMineLimit", c.num(1))],
    ),
    // Additional trap & mine throw
    ("throw an additional trap", |_| {
        vec![base("TrapThrowCount", 1.0)]
    }),
    (
        "(%d+)%% chance to throw up to (%d+) additional traps?",
        |c| vec![base("TrapThrowCount", c.num(2) * c.num(1) / 100.0)],
    ),
    ("throw an additional mine", |_| {
        vec![base("MineThrowCount", 1.0)]
    }),
    (
        "(%d+)%% chance to throw up to (%d+) additional mines?",
        |c| vec![base("MineThrowCount", c.num(2) * c.num(1) / 100.0)],
    ),
    (
        "(%d+)%% chance to throw up to (%d+) additional traps? or mines?",
        |c| {
            vec![
                base("TrapThrowCount", c.num(2) * c.num(1) / 100.0),
                base("MineThrowCount", c.num(2) * c.num(1) / 100.0),
            ]
        },
    ),
    (
        "skills which throw traps throw up to (%d+) additional traps?",
        |c| vec![base("TrapThrowCount", c.num(1))],
    ),
    // Totems
    (
        "can have up to (%d+) additional totems? summoned at a time",
        |c| vec![base("ActiveTotemLimit", c.num(1))],
    ),
    (
        "attack skills can have (%d+) additional totems? summoned at a time",
        |c| vec![base("ActiveTotemLimit", c.num(1)).keywords(KF::ATTACK)],
    ),
    (
        "can [hs][au][vm][em]o?n? 1 additional siege ballista totem per (%d+) dexterity",
        |c| {
            vec![
                base("ActiveBallistaLimit", 1.0)
                    .tag(skill("Siege Ballista"))
                    .tag(per_stat("Dex").div(c.num(1))),
            ]
        },
    ),
    ("totems fire (%d+) additional projectiles", |c| {
        vec![base("ProjectileCount", c.num(1)).keywords(KF::TOTEM)]
    }),
    (
        "([%d%.]+)%% of damage dealt by y?o?u?r? ?totems is leeched to you as life",
        |c| vec![base("DamageLifeLeechToPlayer", c.num(1)).keywords(KF::TOTEM)],
    ),
    (
        "([%d%.]+)%% of damage dealt by y?o?u?r? ?mines is leeched to you as life",
        |c| vec![base("DamageLifeLeechToPlayer", c.num(1)).keywords(KF::MINE)],
    ),
    ("you can cast an additional brand", |_| {
        vec![base("ActiveBrandLimit", 1.0)]
    }),
    ("you can cast (%d+) additional brands", |c| {
        vec![base("ActiveBrandLimit", c.num(1))]
    }),
    (
        "(%d+)%% increased damage while you are wielding a bow and have a totem",
        |c| {
            vec![
                inc("Damage", c.num(1))
                    .tag(cond("HaveTotem"))
                    .tag(cond("UsingBow")),
            ]
        },
    ),
    (
        "each totem applies (%d+)%% increased damage taken to enemies near it",
        |c| {
            vec![enemy(
                inc("DamageTaken", c.num(1)).tag(mult("TotemsSummoned")),
            )]
        },
    ),
    ("totems gain %+(%d+)%% to (%w+) resistance", |c| {
        vec![base(&format!("Totem{}Resist", title(c.text(2))), c.num(1))]
    }),
    ("totems gain %+(%d+)%% to all elemental resistances", |c| {
        vec![base("TotemElementalResist", c.num(1))]
    }),
    (
        "rejuvenation totem also grants mana regeneration equal to 15%% of its life regeneration",
        |_| vec![flag("Condition:RejuvenationTotemManaRegen")],
    ),
    (
        "flamethrower, seismic and lightning spire trap have (%d+)%% increased cooldown recovery rate",
        |c| {
            vec![inc("CooldownRecovery", c.num(1)).tag(skills(&[
                "Flamethrower Trap",
                "Seismic Trap",
                "Lightning Spire Trap",
            ]))]
        },
    ),
    (
        "flamethrower, seismic and lightning spire trap have %-(%d+) cooldown uses?",
        |c| {
            vec![base("AdditionalCooldownUses", -c.num(1)).tag(skills(&[
                "Flamethrower Trap",
                "Seismic Trap",
                "Lightning Spire Trap",
            ]))]
        },
    ),
];

fn trap_and_mine_physical(c: &Captures) -> Vec<Mod> {
    vec![
        base("PhysicalMin", c.num(1)).keywords(KF::TRAP | KF::MINE),
        base("PhysicalMax", c.num(2)).keywords(KF::TRAP | KF::MINE),
    ]
}
