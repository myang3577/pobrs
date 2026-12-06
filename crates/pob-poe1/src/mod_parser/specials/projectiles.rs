//! Whole-line specials for additional projectiles (`ModParser.lua:4504,4668-4681`).

use pob_core::mod_db::{KeywordFlags, Mod, ModFlags, ModTag, ModType};

use super::super::scan::Captures;
use super::super::special::num;

type Build = fn(&Captures) -> Vec<Mod>;

fn projectiles(count: f64, flags: ModFlags, keywords: KeywordFlags) -> Vec<Mod> {
    vec![
        Mod::number("ProjectileCount", ModType::Base, count)
            .with_flags(flags)
            .with_keyword_flags(keywords),
    ]
}

pub(in crate::mod_parser) static PROJECTILE_SPECIALS: &[(&str, Build)] = &[
    (
        "skills used by your traps and mines chain # additional times",
        |c| {
            vec![
                Mod::number("ChainCountMax", ModType::Base, num(c))
                    .with_keyword_flags(KeywordFlags::TRAP | KeywordFlags::MINE),
            ]
        },
    ),
    ("skills chain +# times", |c| {
        vec![Mod::number("ChainCountMax", ModType::Base, num(c))]
    }),
    ("skills chain +1 time", |_| {
        vec![Mod::number("ChainCountMax", ModType::Base, 1.0)]
    }),
    (
        "increases and reductions to projectile speed also apply to damage with bows",
        |_| vec![Mod::flag("ProjectileSpeedAppliesToBowDamage")],
    ),
    (
        "projectiles gain damage as they travel farther, dealing up to #% increased damage with hits to targets",
        |c| {
            vec![
                Mod::number("Damage", ModType::Inc, num(c))
                    .with_flags(ModFlags::HIT | ModFlags::PROJECTILE)
                    .with_tag(ModTag::DistanceRamp {
                        ramp: vec![(35.0, 0.0), (70.0, 1.0)],
                    }),
            ]
        },
    ),
    (
        "projectiles gain damage as they travel farther, dealing up to #% more damage with hits and ailments",
        |c| {
            vec![
                Mod::number("Damage", ModType::More, num(c))
                    .with_keyword_flags(KeywordFlags::HIT | KeywordFlags::AILMENT)
                    .with_tag(ModTag::DistanceRamp {
                        ramp: vec![(35.0, 0.0), (70.0, 1.0)],
                    }),
            ]
        },
    ),
    ("skills fire an additional projectile", |_| {
        projectiles(1.0, ModFlags::NONE, KeywordFlags::NONE)
    }),
    ("totems fire # additional projectiles", |c| {
        projectiles(num(c), ModFlags::NONE, KeywordFlags::TOTEM)
    }),
    ("spells fire an additional projectile", |_| {
        projectiles(1.0, ModFlags::SPELL, KeywordFlags::NONE)
    }),
    ("spells have an additional projectile", |_| {
        projectiles(1.0, ModFlags::SPELL, KeywordFlags::NONE)
    }),
    ("spells fire # additional projectiles", |c| {
        projectiles(num(c), ModFlags::SPELL, KeywordFlags::NONE)
    }),
    ("spells have # additional projectiles", |c| {
        projectiles(num(c), ModFlags::SPELL, KeywordFlags::NONE)
    }),
    ("attacks fire an additional projectile", |_| {
        projectiles(1.0, ModFlags::ATTACK, KeywordFlags::NONE)
    }),
    ("attacks fire # additional projectiles", |c| {
        projectiles(num(c), ModFlags::ATTACK, KeywordFlags::NONE)
    }),
    ("attacks have # additional projectiles", |c| {
        projectiles(num(c), ModFlags::ATTACK, KeywordFlags::NONE)
    }),
    ("wand attacks fire an additional projectile", |_| {
        projectiles(1.0, ModFlags::WAND, KeywordFlags::NONE)
    }),
    ("bow attacks fire an additional arrow", |_| {
        projectiles(1.0, ModFlags::BOW, KeywordFlags::NONE)
    }),
    ("bow attacks fire # additional arrows", |c| {
        projectiles(num(c), ModFlags::NONE, KeywordFlags::ARROW)
    }),
    ("adds an additional arrow", |_| {
        projectiles(1.0, ModFlags::NONE, KeywordFlags::ARROW)
    }),
    ("# additional arrows", |c| {
        projectiles(num(c), ModFlags::NONE, KeywordFlags::ARROW)
    }),
];
