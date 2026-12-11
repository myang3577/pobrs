//! Weapons and hits at the start of a line.

use pob_core::mod_db::{KeywordFlags as KF, ModFlags as MF};

use crate::mod_parser::part::part;
use crate::mod_parser::tag::{cond, mod_flag_or};
use crate::mod_parser::weapons::{WEAPON_1H, WEAPON_2H, WEAPON_MELEE, WEAPON_RANGED};

use crate::mod_parser::parse::PartEntry;

pub(in crate::mod_parser) static HITS: &[PartEntry] = &[
    // Weapon types
    ("^axe attacks [hd][ae][va][el] ", |_| part().flags(MF::AXE)),
    ("^axe or sword attacks [hd][ae][va][el] ", |_| {
        part().tag(mod_flag_or(MF::AXE | MF::SWORD))
    }),
    ("^bow attacks [hd][ae][va][el] ", |_| part().flags(MF::BOW)),
    ("^claw attacks [hd][ae][va][el] ", |_| {
        part().flags(MF::CLAW)
    }),
    ("^claw or dagger attacks [hd][ae][va][el] ", |_| {
        part().tag(mod_flag_or(MF::CLAW | MF::DAGGER))
    }),
    ("^dagger attacks [hd][ae][va][el] ", |_| {
        part().flags(MF::DAGGER)
    }),
    ("^mace or sceptre attacks [hd][ae][va][el] ", |_| {
        part().flags(MF::MACE)
    }),
    ("^mace, sceptre or staff attacks [hd][ae][va][el] ", |_| {
        part().tag(mod_flag_or(MF::MACE | MF::STAFF))
    }),
    ("^staff attacks [hd][ae][va][el] ", |_| {
        part().flags(MF::STAFF)
    }),
    ("^sword attacks [hd][ae][va][el] ", |_| {
        part().flags(MF::SWORD)
    }),
    ("^wand attacks [hd][ae][va][el] ", |_| {
        part().flags(MF::WAND)
    }),
    ("^unarmed attacks [hd][ae][va][el] ", |_| {
        part().flags(MF::UNARMED)
    }),
    ("^attacks with one handed weapons [hd][ae][va][el] ", |_| {
        part().flags(WEAPON_1H)
    }),
    ("^attacks with two handed weapons [hd][ae][va][el] ", |_| {
        part().flags(WEAPON_2H)
    }),
    ("^attacks with melee weapons [hd][ae][va][el] ", |_| {
        part().flags(WEAPON_MELEE)
    }),
    ("^melee weapon hits [hd][ae][va][el] ", |_| {
        part().flags(WEAPON_MELEE | MF::HIT)
    }),
    (
        "^attacks with one handed melee weapons [hd][ae][va][el] ",
        |_| part().flags(WEAPON_1H | WEAPON_MELEE),
    ),
    (
        "^attacks with two handed melee weapons [hd][ae][va][el] ",
        |_| part().flags(WEAPON_2H | WEAPON_MELEE),
    ),
    ("^attacks with ranged weapons [hd][ae][va][el] ", |_| {
        part().flags(WEAPON_RANGED)
    }),
    // Damage types
    ("^attack damage ", |_| part().flags(MF::ATTACK)),
    ("^hits deal ", |_| part().keywords(KF::HIT)),
    ("^melee weapon damage", |_| part().flags(WEAPON_MELEE)),
    ("^deal ", |_| part()),
    ("^critical strikes deal ", |_| {
        part().tag(cond("CriticalStrike"))
    }),
    ("^poisons you inflict with critical strikes have ", |_| {
        part()
            .keywords(KF::POISON | KF::MATCH_ALL)
            .tag(cond("CriticalStrike"))
    }),
];
