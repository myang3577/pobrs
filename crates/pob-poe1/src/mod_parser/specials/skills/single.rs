//! Lines about single skills.

use pob_core::mod_db::ModValue;

use crate::mod_parser::modifier::{ModFields, base, flag, inc, list, max, more, text_list};
use crate::mod_parser::specials::Special;
use crate::mod_parser::tag::{cond, global_limit, mult, skill, skills, skills_exact, slot_number};

pub(super) static SINGLE: &[Special] = &[
    ("boneshatter has (%d+)%% chance to grant %+1 trauma", |c| {
        vec![base("ExtraTrauma", c.num(1)).tag(skill("Boneshatter"))]
    }),
    (
        "allocates (.+) if you have the matching modifiers? on forbidden (.+)",
        |c| {
            vec![list(
                "GrantedAscendancyNode",
                &[
                    ("side", ModValue::from(c.text(2))),
                    ("name", ModValue::from(c.text(1))),
                ],
            )]
        },
    ),
    ("allocates (.+)", |c| {
        vec![text_list("GrantedPassive", c.text(1))]
    }),
    ("battlemage", |_| {
        vec![
            flag("Battlemage"),
            max("MainHandWeaponDamageAppliesToSpells", 100.0),
        ]
    }),
    ("transfiguration of body", |_| {
        vec![flag("TransfigurationOfBody")]
    }),
    ("transfiguration of mind", |_| {
        vec![flag("TransfigurationOfMind")]
    }),
    ("transfiguration of soul", |_| {
        vec![flag("TransfigurationOfSoul")]
    }),
    ("offering skills have (%d+)%% increased duration", |c| {
        vec![inc("Duration", c.num(1)).tag(skills_exact(&[
            "Bone Offering",
            "Flesh Offering",
            "Spirit Offering",
            "Blood Offering",
        ]))]
    }),
    ("offering skills have (%d+)%% reduced duration", |c| {
        vec![inc("Duration", -c.num(1)).tag(skills_exact(&[
            "Bone Offering",
            "Flesh Offering",
            "Spirit Offering",
            "Blood Offering",
        ]))]
    }),
    (
        "while stationary, gain (%d+)%% increased area of effect every second, up to a maximum of (%d+)%%",
        |c| {
            vec![
                inc("AreaOfEffect", c.num(1))
                    .tag([
                        mult("StationarySeconds"),
                        global_limit(c.num(2), "ExpansiveMight"),
                    ])
                    .tag(cond("Stationary")),
            ]
        },
    ),
    (
        "fireball and rolling magma have (%d+)%% more area of effect",
        |c| vec![more("AreaOfEffect", c.num(1)).tag(skills_exact(&["Fireball", "Rolling Magma"]))],
    ),
    (
        "skills supported by unleash have %+(%d) to maximum number of seals",
        |c| vec![base("SealCount", c.num(1))],
    ),
    (
        "left ring slot: skills supported by unleash have %+(%d) to maximum number of seals",
        |c| vec![base("SealCount", c.num(1)).tag(slot_number(1))],
    ),
    (
        "skills supported by unleash have (%d+)%% increased seal gain frequency",
        |c| vec![inc("SealGainFrequency", c.num(1))],
    ),
    ("focus has (%d+)%% increased cooldown recovery rate", |c| {
        vec![inc("FocusCooldownRecovery", c.num(1)).tag(cond("Focused"))]
    }),
    ("focus has (%d+)%% reduced cooldown recovery rate", |c| {
        vec![inc("FocusCooldownRecovery", -c.num(1)).tag(cond("Focused"))]
    }),
    (
        "(%d+)%% more frozen legion and general's cry cooldown recovery rate",
        |c| {
            vec![
                more("CooldownRecovery", c.num(1)).tag(skills(&["Frozen Legion", "General's Cry"])),
            ]
        },
    ),
    (
        "%+(%d+)%% to wave of conviction damage over time multiplier per ([%d%.]+) seconds of duration expired",
        |c| vec![inc("WaveOfConvictionDurationDotMulti", c.num(1))],
    ),
];
