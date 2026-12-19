//! Arrows and bow attacks.

use pob_core::mod_db::{KeywordFlags as KF, ModFlags as MF};

use crate::mod_parser::modifier::{ModFields, base, flag, inc, more};
use crate::mod_parser::skill_type::{SUMMONS_TOTEM, TRIGGERED};
use crate::mod_parser::specials::Special;
use crate::mod_parser::tag::{
    cond, distance_ramp, not_cond, not_skill_type, stat_at_least, stat_at_most,
};

pub(super) static ARROWS: &[Special] = &[
    ("arrows chain %+(%d) times", |c| {
        vec![base("ChainCountMax", c.num(1)).keywords(KF::ARROW)]
    }),
    ("adds an additional arrow", |_| {
        vec![base("ProjectileCount", 1.0).keywords(KF::ARROW)]
    }),
    ("(%d+) additional arrows", |c| {
        vec![base("ProjectileCount", c.num(1)).keywords(KF::ARROW)]
    }),
    ("bow attacks fire an additional arrow", |_| {
        vec![base("ProjectileCount", 1.0).flags(MF::BOW)]
    }),
    ("bow attacks fire (%d+) additional arrows", |c| {
        vec![base("ProjectileCount", c.num(1)).keywords(KF::ARROW)]
    }),
    (
        "bow attacks fire (%d+) additional arrows if you haven't cast dash recently",
        |c| {
            vec![
                base("ProjectileCount", c.num(1))
                    .keywords(KF::ARROW)
                    .tag(not_cond("CastDashRecently")),
            ]
        },
    ),
    // Upstream passes `nil` before the tag to `modLib.createMod`, which stores the tag at index 2.
    // `ipairs` never reaches it, so the line applies to all skills.
    (
        "caustic arrow and scourge arrow fire (%d+)%% more projectiles",
        |c| vec![more("ProjectileCount", c.num(1))],
    ),
    ("arrows pierce an additional target", |_| {
        vec![base("PierceCount", 1.0).keywords(KF::ARROW)]
    }),
    ("arrows pierce (%d+) additional targets", |c| {
        vec![base("PierceCount", c.num(1)).keywords(KF::ARROW)]
    }),
    ("arrows pierce one target", |_| {
        vec![base("PierceCount", 1.0).keywords(KF::ARROW)]
    }),
    ("arrows pierce (%d+) targets?", |c| {
        vec![base("PierceCount", c.num(1)).keywords(KF::ARROW)]
    }),
    ("always pierce with arrows", |_| {
        vec![flag("PierceAllTargets").keywords(KF::ARROW)]
    }),
    ("arrows always pierce", |_| {
        vec![flag("PierceAllTargets").keywords(KF::ARROW)]
    }),
    ("arrows pierce all targets", |_| {
        vec![flag("PierceAllTargets").keywords(KF::ARROW)]
    }),
    ("arrows that pierce cause bleeding", |_| {
        vec![
            base("BleedChance", 100.0)
                .flags(MF::PROJECTILE)
                .keywords(KF::ARROW)
                .tag(stat_at_least("PierceCount", 1.0)),
        ]
    }),
    (
        "arrows that pierce have (%d+)%% chance to [ic][na][fu][ls][ie]c?t? bleeding",
        |c| {
            vec![
                base("BleedChance", c.num(1))
                    .flags(MF::PROJECTILE)
                    .keywords(KF::ARROW)
                    .tag(stat_at_least("PierceCount", 1.0)),
            ]
        },
    ),
    ("arrows that pierce deal (%d+)%% increased damage", |c| {
        vec![
            inc("Damage", c.num(1))
                .flags(MF::PROJECTILE)
                .keywords(KF::ARROW)
                .tag(stat_at_least("PierceCount", 1.0)),
        ]
    }),
    (
        "(%d+)%% increased critical strike chance with arrows that fork",
        |c| {
            vec![
                inc("CritChance", c.num(1))
                    .keywords(KF::ARROW)
                    .tag(stat_at_least("ForkRemaining", 1.0))
                    .tag(stat_at_most("PierceCount", 0.0)),
            ]
        },
    ),
    (
        "arrows that pierce have %+(%d+)%% to critical strike multiplier",
        |c| {
            vec![
                base("CritMultiplier", c.num(1))
                    .keywords(KF::ARROW)
                    .tag(stat_at_least("PierceCount", 1.0)),
            ]
        },
    ),
    ("arrows pierce all targets after forking", |_| {
        vec![
            flag("PierceAllTargets")
                .keywords(KF::ARROW)
                .tag(stat_at_least("ForkedCount", 1.0)),
        ]
    }),
    (
        "bow attacks sacrifice a random damageable minion to fire (%d+) additional arrows?",
        |c| {
            vec![
                base("ProjectileCount", c.num(1))
                    .keywords(KF::ARROW)
                    .tag(cond("SacrificeMinionOnAttack"))
                    .tag(cond("HaveDamageableMinion"))
                    .tag(not_skill_type(TRIGGERED))
                    .tag(not_skill_type(SUMMONS_TOTEM)),
            ]
        },
    ),
    (
        "arrows gain damage as they travel farther, dealing up to (%d+)%% increased damage with hits to targets",
        |c| {
            vec![
                inc("Damage", c.num(1))
                    .flags(MF::HIT)
                    .keywords(KF::ARROW)
                    .tag(distance_ramp(&[(35.0, 0.0), (70.0, 1.0)])),
            ]
        },
    ),
    (
        "arrows gain critical strike chance as they travel farther, up to (%d+)%% increased critical strike chance",
        |c| {
            vec![
                inc("CritChance", c.num(1))
                    .keywords(KF::ARROW)
                    .tag(distance_ramp(&[(35.0, 0.0), (70.0, 1.0)])),
            ]
        },
    ),
];
