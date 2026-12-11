//! Skills that an item grants or triggers.

use crate::mod_parser::specials::Special;
use crate::mod_parser::specials::effects::{granted_skill, trigger_skill};

pub(super) static GRANTED: &[Special] = &[
    // Extra skill/support
    ("grants (%D+)", |c| granted_skill(c.text(1), 1.0, false)),
    ("grants level (%d+) (.+)", |c| {
        granted_skill(c.text(2), c.num(1), false)
    }),
    (
        "grants level (%d+) (.+), which will be used by shaper memory",
        |c| granted_skill(c.text(2), c.num(1), false),
    ),
    (
        "[ct][ar][si][tg]g?e?r?s? level (%d+) (.+) when equipped",
        |c| trigger_skill(c.text(2), c.num(1)).mods(),
    ),
    ("[ct][ar][si][tg]g?e?r?s? level (%d+) (.+) on %a+", |c| {
        trigger_skill(c.text(2), c.num(1)).mods()
    }),
    ("use level (%d+) (.+) on %a+", |c| {
        trigger_skill(c.text(2), c.num(1)).mods()
    }),
    (
        "[ct][ar][si][tg]g?e?r?s? level (%d+) (.+) when you attack",
        |c| trigger_skill(c.text(2), c.num(1)).mods(),
    ),
    (
        "[ct][ar][si][tg]g?e?r?s? level (%d+) (.+) when you deal a critical strike",
        |c| trigger_skill(c.text(2), c.num(1)).mods(),
    ),
    ("[ct][ar][si][tg]g?e?r?s? level (%d+) (.+) when hit", |c| {
        trigger_skill(c.text(2), c.num(1)).mods()
    }),
    (
        "[ct][ar][si][tg]g?e?r?s? level (%d+) (.+) when you kill an enemy",
        |c| trigger_skill(c.text(2), c.num(1)).mods(),
    ),
    (
        "[ct][ar][si][tg]g?e?r?s? level (%d+) (.+) when you use a skill",
        |c| trigger_skill(c.text(2), c.num(1)).mods(),
    ),
    ("(.+) can trigger level (%d+) (.+)", |c| {
        trigger_skill(c.text(3), c.num(2)).source(c.text(1)).mods()
    }),
    (
        "trigger level (%d+) (.+) when you use a skill while you have a spirit charge",
        |c| trigger_skill(c.text(2), c.num(1)).mods(),
    ),
    (
        "trigger level (%d+) (.+) when you hit an enemy while cursed",
        |c| trigger_skill(c.text(2), c.num(1)).mods(),
    ),
    (
        "trigger level (%d+) (.+) when you hit a bleeding enemy",
        |c| trigger_skill(c.text(2), c.num(1)).mods(),
    ),
    (
        "trigger level (%d+) (.+) when you attack with this weapon",
        |c| trigger_skill(c.text(2), c.num(1)).mods(),
    ),
    (
        "trigger level (%d+) (.+) when you hit a rare or unique enemy",
        |c| trigger_skill(c.text(2), c.num(1)).mods(),
    ),
    (
        "trigger level (%d+) (.+) when you hit a rare or unique enemy and have no mark",
        |c| trigger_skill(c.text(2), c.num(1)).mods(),
    ),
    (
        "trigger level (%d+) (.+) when you hit a frozen enemy",
        |c| trigger_skill(c.text(2), c.num(1)).mods(),
    ),
    (
        "trigger level (%d+) (.+) when you kill a frozen enemy",
        |c| trigger_skill(c.text(2), c.num(1)).mods(),
    ),
    ("trigger level (%d+) (.+) when you consume a corpse", |c| {
        trigger_skill(
            match c.text(2) {
                "summon phantasm skill" => "triggered summon phantasm skill",
                name => name,
            },
            c.num(1),
        )
        .mods()
    }),
    ("trigger level (%d+) (.+) when you attack with a bow", |c| {
        trigger_skill(c.text(2), c.num(1)).mods()
    }),
    ("trigger level (%d+) (.+) when you block", |c| {
        trigger_skill(c.text(2), c.num(1)).mods()
    }),
    (
        "trigger level (%d+) (.+) when animated guardian kills an enemy",
        |c| trigger_skill(c.text(2), c.num(1)).mods(),
    ),
    (
        "trigger level (%d+) (.+) when you lose cat's stealth",
        |c| trigger_skill(c.text(2), c.num(1)).mods(),
    ),
    (
        "trigger level (%d+) (.+) when your trap is triggered",
        |c| trigger_skill(c.text(2), c.num(1)).mods(),
    ),
    ("trigger level (%d+) (.+) on hit with this weapon", |c| {
        trigger_skill(c.text(2), c.num(1)).mods()
    }),
    ("trigger level (%d+) (.+) on melee hit", |c| {
        trigger_skill(c.text(2), c.num(1)).mods()
    }),
    ("trigger level (%d+) (.+) on melee hit while cursed", |c| {
        trigger_skill(c.text(2), c.num(1)).mods()
    }),
    (
        "trigger level (%d+) (.+) on melee hit with this weapon",
        |c| trigger_skill(c.text(2), c.num(1)).mods(),
    ),
    (
        "trigger level (%d+) (.+) every [%d%.]+ seconds while phasing",
        |c| trigger_skill(c.text(2), c.num(1)).mods(),
    ),
    (
        "trigger level (%d+) (.+) when you gain avian's might or avian's flight",
        |c| trigger_skill(c.text(2), c.num(1)).mods(),
    ),
    (
        "trigger level (%d+) (.+) on melee hit if you have at least (%d+) strength",
        |c| trigger_skill(c.text(2), c.num(1)).mods(),
    ),
    (
        "trigger level (%d+) (.+) on critical strike with cleave or reave",
        |c| trigger_skill(c.text(2), c.num(1)).on_crit().mods(),
    ),
    ("trigger level (%d+) (.+) on melee critical strike", |c| {
        trigger_skill(c.text(2), c.num(1)).on_crit().mods()
    }),
    (
        "trigger level (%d+) (.+) on critical strike against marked unique enemy",
        |c| trigger_skill(c.text(2), c.num(1)).on_crit().mods(),
    ),
    ("trigger level (%d+) (.+) on critical strike", |c| {
        trigger_skill(c.text(2), c.num(1)).on_crit().mods()
    }),
    (
        "trigger level (%d+) (.+) when you take a critical strike from a unique enemy",
        |c| trigger_skill(c.text(2), c.num(1)).mods(),
    ),
    (
        "trigger level (%d+) (.+) when you suppress spell damage from a unique enemy",
        |c| trigger_skill(c.text(2), c.num(1)).mods(),
    ),
    (
        "trigger level (%d+) (.+) when you block damage from a unique enemy",
        |c| trigger_skill(c.text(2), c.num(1)).mods(),
    ),
    (
        "trigger level (%d+) (.+) on taking a savage hit from a unique enemy",
        |c| trigger_skill(c.text(2), c.num(1)).mods(),
    ),
    (
        "trigger level (%d+) (.+) when a totem dies while a unique enemy is in your presence",
        |c| trigger_skill(c.text(2), c.num(1)).mods(),
    ),
    (
        "trigger level (%d+) (.+) when you use a travel skill while a unique enemy is in your presence",
        |c| trigger_skill(c.text(2), c.num(1)).mods(),
    ),
    (
        "trigger level (%d+) (.+) when you reach maximum rage while a unique enemy is in your presence",
        |c| trigger_skill(c.text(2), c.num(1)).mods(),
    ),
    (
        "trigger level (%d+) (.+) when you reach low life while a unique enemy is in your presence",
        |c| trigger_skill(c.text(2), c.num(1)).mods(),
    ),
    (
        "trigger level (%d+) (.+) when energy shield recharge starts while a unique enemy is in your presence",
        |c| trigger_skill(c.text(2), c.num(1)).mods(),
    ),
    ("trigger level (%d+) (.+) when your ward breaks", |c| {
        trigger_skill(c.text(2), c.num(1)).mods()
    }),
    ("trigger level (%d+) (.+) once every second", |c| {
        trigger_skill(c.text(2), c.num(1)).mods()
    }),
    ("triggers level (%d+) (.+)", |c| {
        trigger_skill(c.text(2), c.num(1)).mods()
    }),
    (
        "trigger level (%d+) (.+) on attack critical strike against a rare or unique enemy and y?o?u? ?have no mark",
        |c| trigger_skill(c.text(2), c.num(1)).on_crit().mods(),
    ),
    ("triggers level (%d+) (.+) when equipped", |c| {
        trigger_skill(c.text(2), c.num(1)).mods()
    }),
    ("triggers level (%d+) (.+) when allocated", |c| {
        trigger_skill(c.text(2), c.num(1)).mods()
    }),
    (
        "(%d+)%% chance to attack with level (%d+) (.+) on melee hit",
        |c| trigger_skill(c.text(3), c.num(2)).chance(c.num(1)).mods(),
    ),
    (
        "(%d+)%% chance to trigger level (%d+) (.+) when animated weapon kills an enemy",
        |c| trigger_skill(c.text(3), c.num(2)).chance(c.num(1)).mods(),
    ),
    (
        "(%d+)%% chance to trigger level (%d+) (.+) on melee hit",
        |c| trigger_skill(c.text(3), c.num(2)).chance(c.num(1)).mods(),
    ),
];
