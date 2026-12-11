//! Attributes and what they give.

use pob_core::mod_db::ModFlags as MF;

use crate::mod_parser::modifier::{ModFields, base, flag, inc, over};
use crate::mod_parser::specials::Special;
use crate::mod_parser::tag::per_stat;

pub(super) static ATTRIBUTES: &[Special] = &[
    ("intelligence provides no bonus to energy shield", |_| {
        vec![flag("NoIntBonusToES")]
    }),
    (
        "intelligence provides no inherent bonus to energy shield",
        |_| vec![flag("NoIntBonusToES")],
    ),
    ("gain accuracy rating equal to your intelligence", |_| {
        vec![base("Accuracy", 1.0).tag(per_stat("Int"))]
    }),
    (
        "intelligence is added to accuracy rating with wands",
        |_| vec![base("Accuracy", 1.0).flags(MF::WAND).tag(per_stat("Int"))],
    ),
    (
        "dexterity's accuracy bonus instead grants %+(%d+) to accuracy rating per dexterity",
        |c| vec![over("DexAccBonusOverride", c.num(1))],
    ),
    (
        "items and gems have (%d+)%% reduced attribute requirements",
        |c| vec![inc("GlobalAttributeRequirements", -c.num(1))],
    ),
    (
        "items and gems have (%d+)%% increased attribute requirements",
        |c| vec![inc("GlobalAttributeRequirements", c.num(1))],
    ),
    (
        "strength's damage bonus instead grants (%d+)%% increased melee physical damage per (%d+) strength",
        |c| vec![base("StrDmgBonusRatioOverride", c.num(1) / c.num(2))],
    ),
    (
        "modifiers to attributes instead apply to omniscience",
        |_| vec![flag("Omniscience")],
    ),
    (
        "attribute requirements can be satisfied by (%d+)%% of omniscience",
        |c| {
            vec![
                inc("OmniAttributeRequirements", c.num(1)),
                flag("OmniscienceRequirements"),
            ]
        },
    ),
    ("strength provides no bonus to maximum life", |_| {
        vec![flag("NoStrBonusToLife")]
    }),
    (
        "strength provides no inherent bonus to maximum life",
        |_| vec![flag("NoStrBonusToLife")],
    ),
    ("intelligence provides no bonus to maximum mana", |_| {
        vec![flag("NoIntBonusToMana")]
    }),
    (
        "intelligence provides no inherent bonus to maximum mana",
        |_| vec![flag("NoIntBonusToMana")],
    ),
];
