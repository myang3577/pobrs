//! Spell suppression and block chance.

use crate::mod_parser::modifier::{ModFields, aura, base, enemy, flag, more};
use crate::mod_parser::specials::Special;
use crate::mod_parser::tag::{cond, mult, not_cond, percent_stat, stat_at_least};

pub(super) static SUPPRESSION: &[Special] = &[
    // Suppression
    ("y?o?u?r? ?chance to suppress spell damage is lucky", |_| {
        vec![flag("SpellSuppressionChanceIsLucky")]
    }),
    (
        "y?o?u?r? ?chance to suppress spell damage is unlucky",
        |_| vec![flag("SpellSuppressionChanceIsUnlucky")],
    ),
    ("prevent %+(%d+)%% of suppressed spell damage", |c| {
        vec![base("SpellSuppressionEffect", c.num(1))]
    }),
    (
        "prevent %+(%d+)%% of suppressed spell damage per hit suppressed recently",
        |c| vec![base("SpellSuppressionEffect", c.num(1)).tag(mult("HitsSuppressedRecently"))],
    ),
    (
        "prevent %+(%d+)%% of suppressed spell damage if you have not suppressed spell damage recently",
        |c| vec![base("SpellSuppressionEffect", c.num(1)).tag(not_cond("SuppressedRecently"))],
    ),
    (
        "inflict fire, cold and lightning exposure on enemies when you suppress their spell damage",
        |_| {
            vec![
                enemy(base("FireExposure", -10.0))
                    .tag(cond("Effective"))
                    .tag(cond("SuppressedRecently")),
                enemy(base("ColdExposure", -10.0))
                    .tag(cond("Effective"))
                    .tag(cond("SuppressedRecently")),
                enemy(base("LightningExposure", -10.0))
                    .tag(cond("Effective"))
                    .tag(cond("SuppressedRecently")),
            ]
        },
    ),
    (
        "critical strike chance is increased by chance to suppress spell damage",
        |_| vec![flag("CritChanceIncreasedBySpellSuppressChance")],
    ),
    (
        "you take (%d+)%% reduced extra damage from suppressed critical strikes",
        |c| vec![base("ReduceSuppressedCritExtraDamage", c.num(1))],
    ),
    (
        "+(%d+)%% chance to suppress spell damage if your e?q?u?i?p?p?e?d? ?boots, helmet and gloves have evasion",
        |c| {
            vec![
                base("SpellSuppressionChance", c.num(1))
                    .tag(stat_at_least("EvasionOnBoots", 1.0))
                    .tag(stat_at_least("EvasionOnHelmet", 1.0))
                    .tag(stat_at_least("EvasionOnGloves", 1.0)),
            ]
        },
    ),
    (
        "evasion rating is doubled against projectile attacks",
        |_| vec![more("ProjectileEvasion", 100.0)],
    ),
    ("evasion rating is doubled against melee attacks", |_| {
        vec![more("MeleeEvasion", 100.0)]
    }),
    (
        "+(%d+)%% chance to suppress spell damage for each dagger you're wielding",
        |c| {
            vec![
                base("SpellSuppressionChance", c.num(1)).tag(cond("UsingDagger")),
                base("SpellSuppressionChance", c.num(1)).tag(cond("DualWieldingDaggers")),
            ]
        },
    ),
    (
        "if you have blocked recently, you and nearby allies regenerate (%d+)%% of life per second",
        |c| vec![aura(base("LifeRegenPercent", c.num(1))).tag(cond("BlockedRecently"))],
    ),
    (
        "you are at maximum chance to block attack damage if you have not blocked recently",
        |_| vec![flag("MaxBlockIfNotBlockedRecently").tag(not_cond("BlockedRecently"))],
    ),
    (
        "you are at maximum chance to block spell damage if you have not blocked recently",
        |_| vec![flag("MaxSpellBlockIfNotBlockedRecently").tag(not_cond("BlockedRecently"))],
    ),
    (
        "%+(%d+)%% chance to block attack damage if you have not blocked recently",
        |c| vec![base("BlockChance", c.num(1)).tag(not_cond("BlockedRecently"))],
    ),
    (
        "%+(%d+)%% chance to block spell damage if you have not blocked recently",
        |c| vec![base("SpellBlockChance", c.num(1)).tag(not_cond("BlockedRecently"))],
    ),
    ("y?o?u?r? ?chance to block is lucky", |_| {
        vec![
            flag("BlockChanceIsLucky"),
            flag("ProjectileBlockChanceIsLucky"),
            flag("SpellBlockChanceIsLucky"),
            flag("SpellProjectileBlockChanceIsLucky"),
        ]
    }),
    ("y?o?u?r? ?chance to block attack damage is lucky", |_| {
        vec![
            flag("BlockChanceIsLucky"),
            flag("ProjectileBlockChanceIsLucky"),
        ]
    }),
    ("y?o?u?r? ?chance to block attack damage is unlucky", |_| {
        vec![
            flag("BlockChanceIsUnlucky"),
            flag("ProjectileBlockChanceIsUnlucky"),
        ]
    }),
    ("y?o?u?r? ?chance to block is unlucky", |_| {
        vec![
            flag("BlockChanceIsUnlucky"),
            flag("ProjectileBlockChanceIsUnlucky"),
            flag("SpellBlockChanceIsUnlucky"),
            flag("SpellProjectileBlockChanceIsUnlucky"),
        ]
    }),
    ("y?o?u?r? ?chance to block spell damage is lucky", |_| {
        vec![
            flag("SpellBlockChanceIsLucky"),
            flag("SpellProjectileBlockChanceIsLucky"),
        ]
    }),
    ("y?o?u?r? ?chance to block spell damage is unlucky", |_| {
        vec![
            flag("SpellBlockChanceIsUnlucky"),
            flag("SpellProjectileBlockChanceIsUnlucky"),
        ]
    }),
    (
        "your lucky or unlucky effects use the best or worst from three rolls instead of two",
        |_| vec![flag("ExtremeLuck")],
    ),
    (
        "chance to block attack or spell damage is lucky if you've blocked recently",
        |_| {
            vec![
                flag("BlockChanceIsLucky").tag(cond("BlockedRecently")),
                flag("ProjectileBlockChanceIsLucky").tag(cond("BlockedRecently")),
                flag("SpellBlockChanceIsLucky").tag(cond("BlockedRecently")),
                flag("SpellProjectileBlockChanceIsLucky").tag(cond("BlockedRecently")),
            ]
        },
    ),
    (
        "([%d%.]+)%% of evasion rating is regenerated as life per second while focus?sed",
        |c| {
            vec![
                base("LifeRegen", 1.0)
                    .tag(percent_stat("Evasion", c.num(1)))
                    .tag(cond("Focused")),
            ]
        },
    ),
];
