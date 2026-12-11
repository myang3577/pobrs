//! Levels and quality of gems.

use crate::mod_parser::modifier::{ModFields, base};
use crate::mod_parser::specials::Special;
use crate::mod_parser::specials::effects::{gem_property, scaled_gem_property, socket_property};
use crate::mod_parser::tag::{TagFields, socketed};

pub(super) static LEVELS: &[Special] = &[
    // Global gem modifiers
    ("([%+%-]%d+)%%? to (%a+) of all (.+) gems", |c| {
        vec![scaled_gem_property(c.text(3), c.text(2), c.num(1))]
    }),
    (
        "gems socketed in red sockets have [%+%-](%d+) to level",
        |c| vec![gem_property("all", "level", c.num(1)).tag(socketed().color("R"))],
    ),
    (
        "gems socketed in green sockets have [%+%-](%d+)%% to quality",
        |c| vec![gem_property("all", "quality", c.num(1)).tag(socketed().color("G"))],
    ),
    (
        "%+(%d+)%% to fire resistance when socketed with a red gem",
        |c| {
            vec![socket_property(
                base("FireResist", c.num(1)),
                "strength",
                &[1],
            )]
        },
    ),
    (
        "%+(%d+)%% to cold resistance when socketed with a green gem",
        |c| {
            vec![socket_property(
                base("ColdResist", c.num(1)),
                "dexterity",
                &[1],
            )]
        },
    ),
    (
        "%+(%d+)%% to lightning resistance when socketed with a blue gem",
        |c| {
            vec![socket_property(
                base("LightningResist", c.num(1)),
                "intelligence",
                &[1],
            )]
        },
    ),
];
