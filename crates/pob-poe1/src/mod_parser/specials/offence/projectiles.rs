//! Projectiles.

use pob_core::mod_db::{KeywordFlags as KF, ModFlags as MF};

use crate::mod_parser::modifier::{ModFields, base, flag, inc};
use crate::mod_parser::skill_type::{CHAINS, LIGHTNING, PROJECTILE, RANGED_ATTACK};
use crate::mod_parser::specials::Special;
use crate::mod_parser::tag::{
    cond, distance_ramp, enemy_cond, mod_flag_or, mult_at_least, not_skill_type, per_stat,
    skill_type, skills, skills_exact, slot_number, stat_at_least, stat_at_least_stat,
};
use crate::mod_parser::text::title;

pub(super) static PROJECTILES: &[Special] = &[
    // Projectiles
    ("skills chain %+(%d) times", |c| {
        vec![base("ChainCountMax", c.num(1))]
    }),
    ("projectiles chain an additional time", |_| {
        vec![base("ChainCountMax", 1.0).flags(MF::PROJECTILE)]
    }),
    ("projectiles chain %+(%d) times", |c| {
        vec![base("ChainCountMax", c.num(1)).flags(MF::PROJECTILE)]
    }),
    (
        "skills chain an additional time while at maximum frenzy charges",
        |_| {
            vec![
                base("ChainCountMax", 1.0)
                    .tag(stat_at_least_stat("FrenzyCharges", "FrenzyChargesMax")),
            ]
        },
    ),
    ("attacks chain an additional time when in main hand", |_| {
        vec![
            base("ChainCountMax", 1.0)
                .flags(MF::ATTACK)
                .tag(slot_number(1)),
        ]
    }),
    (
        "attacks fire an additional projectile when in off hand",
        |_| {
            vec![
                base("ProjectileCount", 1.0)
                    .flags(MF::ATTACK)
                    .tag(slot_number(2)),
            ]
        },
    ),
    (
        "projectiles chain %+(%d) times while you have phasing",
        |c| {
            vec![
                base("ChainCountMax", c.num(1))
                    .flags(MF::PROJECTILE)
                    .tag(cond("Phasing")),
            ]
        },
    ),
    (
        "projectiles can chain from any number of additional targets in close range",
        |_| {
            vec![
                base("ChainCountMax", f64::INFINITY)
                    .flags(MF::PROJECTILE)
                    .tag(cond("AtCloseRange")),
            ]
        },
    ),
    ("projectiles split towards %+(%d) targets", |c| {
        vec![base("SplitCount", c.num(1))]
    }),
    ("wand attacks fire an additional projectile", |_| {
        vec![base("ProjectileCount", 1.0).flags(MF::WAND)]
    }),
    ("skills fire an additional projectile", |_| {
        vec![base("ProjectileCount", 1.0)]
    }),
    (
        "skills fire an additional projectile if you've been hit recently",
        |_| vec![base("ProjectileCount", 1.0).tag(cond("BeenHitRecently"))],
    ),
    (
        "skills fire an additional projectile if you've used a movement skill recently",
        |_| vec![base("ProjectileCount", 1.0).tag(cond("UsedMovementSkillRecently"))],
    ),
    (
        "skills fire an additional projectile if (%d+) (%a+) items are equipped",
        |c| {
            vec![base("ProjectileCount", 1.0).tag(mult_at_least(
                &format!("{}Item", title(c.text(2))),
                c.num(1),
            ))]
        },
    ),
    ("spells [hf][ai][vr]e an additional projectile", |_| {
        vec![base("ProjectileCount", 1.0).flags(MF::SPELL)]
    }),
    ("spells [hf][ai][vr]e (%d+) additional projectiles", |c| {
        vec![base("ProjectileCount", c.num(1)).flags(MF::SPELL)]
    }),
    ("attacks fire an additional projectile", |_| {
        vec![base("ProjectileCount", 1.0).flags(MF::ATTACK)]
    }),
    ("attacks [hf][ai][vr]e (%d+) additional projectiles", |c| {
        vec![base("ProjectileCount", c.num(1)).flags(MF::ATTACK)]
    }),
    (
        "attacks [hf][ai][vr]e (%d+) additional projectiles? when in off hand",
        |c| {
            vec![
                base("ProjectileCount", c.num(1))
                    .flags(MF::ATTACK)
                    .tag(slot_number(2)),
            ]
        },
    ),
    ("fire at most 1 projectile", |_| {
        vec![flag("SingleProjectile")]
    }),
    (
        "attacks have an additional projectile when in off hand",
        |_| {
            vec![
                base("ProjectileCount", 1.0)
                    .flags(MF::ATTACK)
                    .tag(slot_number(2)),
            ]
        },
    ),
    (
        "essence drain and soulrend fire (%d+) additional projectiles",
        |c| vec![base("ProjectileCount", c.num(1)).tag(skills(&["Essence Drain", "Soulrend"]))],
    ),
    (
        "(%d+)%% reduced essence drain and soulrend projectile speed",
        |c| vec![inc("ProjectileSpeed", -c.num(1)).tag(skills(&["Essence Drain", "Soulrend"]))],
    ),
    (
        "tornado shot fires an additional secondary projectile",
        |_| vec![base("tornadoShotSecondaryProjectiles", 1.0).tag(skills_exact(&["Tornado Shot"]))],
    ),
    (
        "tornado shot fires 2 additional secondary projectiles",
        |_| vec![base("tornadoShotSecondaryProjectiles", 2.0).tag(skills_exact(&["Tornado Shot"]))],
    ),
    ("projectiles pierce an additional target", |_| {
        vec![base("PierceCount", 1.0)]
    }),
    ("projectiles pierce (%d+) targets?", |c| {
        vec![base("PierceCount", c.num(1))]
    }),
    ("projectiles pierce (%d+) additional targets?", |c| {
        vec![base("PierceCount", c.num(1))]
    }),
    (
        "projectiles pierce (%d+) additional targets while you have phasing",
        |c| vec![base("PierceCount", c.num(1)).tag(cond("Phasing"))],
    ),
    (
        "projectiles pierce (%d+) additional targets if (%d+) (%a+) items are equipped",
        |c| {
            vec![base("PierceCount", c.num(1)).tag(mult_at_least(
                &format!("{}Item", title(c.text(3))),
                c.num(2),
            ))]
        },
    ),
    (
        "projectiles pierce all targets while you have phasing",
        |_| vec![flag("PierceAllTargets").tag(cond("Phasing"))],
    ),
    ("projectiles pierce all burning enemies", |_| {
        vec![flag("PierceAllTargets").tag(enemy_cond("Burning"))]
    }),
    (
        "projectiles gain (%d+)%% of non%-chaos damage as extra chaos damage per chain",
        |c| {
            vec![
                base("NonChaosDamageGainAsChaos", c.num(1))
                    .flags(MF::PROJECTILE)
                    .tag(per_stat("Chain")),
            ]
        },
    ),
    (
        "projectiles that have chained gain (%d+)%% of non%-chaos damage as extra chaos damage",
        |c| {
            vec![
                base("NonChaosDamageGainAsChaos", c.num(1))
                    .flags(MF::PROJECTILE)
                    .tag(stat_at_least("Chain", 1.0)),
            ]
        },
    ),
    (
        "left ring slot: projectiles from spells cannot chain",
        |_| {
            vec![
                flag("CannotChain")
                    .flags(MF::SPELL | MF::PROJECTILE)
                    .tag(slot_number(1)),
            ]
        },
    ),
    ("left ring slot: projectiles from spells fork", |_| {
        vec![
            flag("ForkOnce")
                .flags(MF::SPELL | MF::PROJECTILE)
                .tag(slot_number(1)),
            base("ForkCountMax", 1.0)
                .flags(MF::SPELL | MF::PROJECTILE)
                .tag(slot_number(1)),
        ]
    }),
    (
        "right ring slot: projectiles from spells chain %+1 times",
        |_| {
            vec![
                base("ChainCountMax", 1.0)
                    .flags(MF::SPELL | MF::PROJECTILE)
                    .tag(slot_number(2)),
            ]
        },
    ),
    (
        "right ring slot: projectiles from spells cannot fork",
        |_| {
            vec![
                flag("CannotFork")
                    .flags(MF::SPELL | MF::PROJECTILE)
                    .tag(slot_number(2)),
            ]
        },
    ),
    ("projectiles from spells cannot pierce", |_| {
        vec![flag("CannotPierce").flags(MF::SPELL)]
    }),
    ("projectiles fork", |_| {
        vec![
            flag("ForkOnce").flags(MF::PROJECTILE),
            base("ForkCountMax", 1.0).flags(MF::PROJECTILE),
        ]
    }),
    ("projectiles from attacks fork", |_| {
        vec![
            flag("ForkOnce")
                .flags(MF::PROJECTILE)
                .tag(skill_type(RANGED_ATTACK)),
            base("ForkCountMax", 1.0)
                .flags(MF::PROJECTILE)
                .tag(skill_type(RANGED_ATTACK)),
        ]
    }),
    ("projectiles from attacks fork an additional time", |_| {
        vec![
            flag("ForkTwice")
                .flags(MF::PROJECTILE)
                .tag(skill_type(RANGED_ATTACK)),
            base("ForkCountMax", 1.0)
                .flags(MF::PROJECTILE)
                .tag(skill_type(RANGED_ATTACK)),
        ]
    }),
    (
        "projectiles from attacks can fork (%d+) additional times?",
        |c| {
            vec![
                flag("ForkTwice")
                    .flags(MF::PROJECTILE)
                    .tag(skill_type(RANGED_ATTACK)),
                base("ForkCountMax", c.num(1))
                    .flags(MF::PROJECTILE)
                    .tag(skill_type(RANGED_ATTACK)),
            ]
        },
    ),
    (
        "modifiers to number of projectiles instead apply to the number of targets projectiles split towards",
        |_| {
            vec![
                flag("NoAdditionalProjectiles"),
                flag("AdditionalProjectilesAddSplitsInstead"),
            ]
        },
    ),
    (
        "modifiers to number of projectiles do not apply to fireball and rolling magma",
        |_| vec![flag("NoAdditionalProjectiles").tag(skills_exact(&["Fireball", "Rolling Magma"]))],
    ),
    (
        "attack skills fire an additional projectile while wielding a claw or dagger",
        |_| {
            vec![
                base("ProjectileCount", 1.0)
                    .flags(MF::ATTACK)
                    .tag(mod_flag_or(MF::CLAW | MF::DAGGER)),
            ]
        },
    ),
    (
        "skills fire (%d+) additional projectiles for 4 seconds after you consume a total of 12 steel shards",
        |c| vec![base("ProjectileCount", c.num(1)).tag(cond("Consumed12SteelShardsRecently"))],
    ),
    (
        "skills fire (%d+) additional projectiles for 4 seconds after you consume a total of 8 steel shards",
        |c| vec![base("ProjectileCount", c.num(1)).tag(cond("Consumed8SteelShardsRecently"))],
    ),
    (
        "non%-projectile chaining lightning skills chain %+(%d+) times",
        |c| {
            vec![
                base("ChainCountMax", c.num(1))
                    .tag(not_skill_type(PROJECTILE))
                    .tag(skill_type(CHAINS))
                    .tag(skill_type(LIGHTNING)),
            ]
        },
    ),
    (
        "projectiles deal (%d+)%% increased damage with hits to targets at the start of their movement, reducing to (%d+)%% as they travel farther",
        |c| {
            vec![
                inc("Damage", c.num(1))
                    .flags(MF::HIT | MF::PROJECTILE)
                    .tag(distance_ramp(&[(35.0, 1.0), (70.0, 0.0)])),
            ]
        },
    ),
    (
        "projectiles deal (%d+)%% increased damage with hits and ailments for each time they have chained",
        |c| {
            vec![
                inc("Damage", c.num(1))
                    .keywords(KF::HIT | KF::AILMENT)
                    .tag(per_stat("Chain"))
                    .tag(skill_type(PROJECTILE)),
            ]
        },
    ),
    (
        "projectiles deal (%d+)%% increased damage with hits and ailments for each enemy pierced",
        |c| {
            vec![
                inc("Damage", c.num(1))
                    .keywords(KF::HIT | KF::AILMENT)
                    .tag(per_stat("PiercedCount"))
                    .tag(skill_type(PROJECTILE)),
            ]
        },
    ),
    ("(%d+)%% increased bonuses gained from equipped (.+)", |c| {
        vec![inc(
            &format!("EffectOfBonusesFrom{}", title(c.text(2))),
            c.num(1),
        )]
    }),
    ("(%d+)%% reduced bonuses gained from equipped (.+)", |c| {
        vec![inc(
            &format!("EffectOfBonusesFrom{}", title(c.text(2))),
            -c.num(1),
        )]
    }),
];
