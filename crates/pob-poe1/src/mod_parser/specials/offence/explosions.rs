//! Enemies that explode.

use pob_core::mod_db::ModFlags as MF;

use crate::mod_parser::modifier::{ModFields, base, enemy, flag, inc};
use crate::mod_parser::specials::Special;
use crate::mod_parser::specials::effects::explode;
use crate::mod_parser::tag::{TagFields, cond, enemy_cond, mult_at_least, per_stat};

pub(super) static EXPLOSIONS: &[Special] = &[
    ("(%d+)%% chance to hinder enemies on hit with spells", |c| {
        vec![base("HinderChance", c.num(1)).flags(MF::SPELL)]
    }),
    ("(%d+)%% global chance to blind enemies on hit", |c| {
        vec![base("BlindChance", c.num(1))]
    }),
    (
        "(%d+)%% increased life recovery rate per (%d+)%% missing unreserved life",
        |c| {
            vec![
                inc("LifeRecoveryRate", c.num(1))
                    .tag(per_stat("MissingUnreservedLifePercent").div(c.num(2))),
            ]
        },
    ),
    ("%+(%d+) to number of sacred wisps summoned", |c| {
        vec![base("SacredWispsSummoned", c.num(1))]
    }),
    // Explode mods
    (
        "enemies you kill have a (%d+)%% chance to explode, dealing a (.+) of their maximum life as (.+) damage",
        |c| explode(c.num(1), c.text(2), c.text(3), &[]),
    ),
    (
        "enemies you kill have ?a? ?(%d+)%% chance to explode, dealing (%d+)%% of their maximum life as (.+) damage",
        |c| explode(c.num(1), c.text(2), c.text(3), &[]),
    ),
    (
        "enemies you or your totems kill have (%d+)%% chance to explode, dealing (%d+)%% of their maximum life as (.+) damage",
        |c| explode(c.num(1), c.text(2), c.text(3), &[]),
    ),
    (
        "enemies you kill while using pride have (%d+)%% chance to explode, dealing a (.+) of their maximum life as (.+) damage",
        |c| explode(c.num(1), c.text(2), c.text(3), &[cond("AffectedByPride")]),
    ),
    (
        "enemies you kill during effect have a (%d+)%% chance to explode, dealing a (.+) of their maximum life as damage of a random element",
        |c| explode(c.num(1), c.text(2), "randomElement", &[cond("UsingFlask")]),
    ),
    (
        "enemies you kill while affected by glorious madness have a (%d+)%% chance to explode, dealing a (.+) of their life as (.+) damage",
        |c| {
            explode(
                c.num(1),
                c.text(2),
                c.text(3),
                &[cond("AffectedByGloriousMadness")],
            )
        },
    ),
    (
        "enemies killed with attack hits have a (%d+)%% chance to explode, dealing a (.+) of their life as (.+) damage",
        |c| explode(c.num(1), c.text(2), c.text(3), &[]),
    ),
    (
        "enemies killed with wand hits have a (%d+)%% chance to explode, dealing a (.+) of their life as (.+) damage",
        |c| explode(c.num(1), c.text(2), c.text(3), &[cond("UsingWand")]),
    ),
    (
        "cursed enemies you or your minions kill have a (%d+)%% chance to explode, dealing a (.+) of their maximum life as (.+) damage",
        |c| explode(c.num(1), c.text(2), c.text(3), &[enemy_cond("Cursed")]),
    ),
    (
        "enemies you kill explode, dealing (%d+)%% of their life as (.+) damage",
        |c| explode(100.0, c.text(1), c.text(2), &[]),
    ),
    (
        "enemies killed explode dealing (%d+)%% of their life as (.+) damage",
        |c| explode(100.0, c.text(1), c.text(2), &[]),
    ),
    (
        "enemies on fungal ground you kill explode, dealing (%d+)%% of their life as (.+) damage",
        |c| explode(100.0, c.text(1), c.text(2), &[enemy_cond("OnFungalGround")]),
    ),
    (
        "enemies killed with attack or spell hits explode, dealing (%d+)%% of their life as (.+) damage",
        |c| explode(100.0, c.text(1), c.text(2), &[]),
    ),
    (
        "shocked enemies you kill explode, dealing (%d+)%% of their life as (.+) damage which cannot shock",
        |c| explode(100.0, c.text(1), c.text(2), &[enemy_cond("Shocked")]),
    ),
    (
        "ignited enemies you kill explode, dealing (%d+)%% of their life as (.+) damage which cannot ignite",
        |c| explode(100.0, c.text(1), c.text(2), &[enemy_cond("Ignited")]),
    ),
    (
        "bleeding enemies you kill explode, dealing (%d+)%% of their maximum life as (.+) damage",
        |c| explode(100.0, c.text(1), c.text(2), &[enemy_cond("Bleeding")]),
    ),
    (
        "burning enemies you kill have a (%d+)%% chance to explode, dealing a (.+) of their maximum life as (.+) damage",
        |c| explode(100.0, c.text(1), c.text(2), &[enemy_cond("Burning")]),
    ),
    (
        "non-aura curses you inflict are not removed from dying enemies",
        |_| Vec::new(),
    ),
    (
        "enemies near corpses affected by your curses are blinded",
        |_| {
            vec![
                enemy(flag("Condition:Blinded"))
                    .tag(mult_at_least("NearbyCorpse", 1.0))
                    .tag(enemy_cond("Cursed")),
            ]
        },
    ),
    (
        "enemies killed near corpses affected by your curses explode, dealing (%d+)%% of their life as (.+) damage",
        |c| {
            explode(
                100.0,
                c.text(1),
                c.text(2),
                &[mult_at_least("NearbyCorpse", 1.0), enemy_cond("Cursed")],
            )
        },
    ),
    (
        "enemies taunted by your warcries explode on death, dealing (%d+)%% of their maximum life as (.+) damage",
        |c| {
            explode(
                100.0,
                c.text(1),
                c.text(2),
                &[enemy_cond("Taunted"), cond("UsedWarcryRecently")],
            )
        },
    ),
    (
        "totems explode on death, dealing (%d+)%% of their life as (.+) damage",
        |c| explode(100.0, c.text(1), c.text(2), &[]),
    ),
    (
        "nearby corpses explode when you warcry, dealing (%d+)%% of their life as (.+) damage",
        |c| explode(100.0, c.text(1), c.text(2), &[]),
    ),
];
