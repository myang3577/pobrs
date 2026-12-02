//! Name phrases of the magnitude of non-damaging ailments (`ModParser.lua:790`, `810`, `818`).

use super::tables::NameEntry;
use pob_core::mod_db::{KeywordFlags, ModFlags};

const fn names(names: &'static [&'static str]) -> NameEntry {
    NameEntry {
        names,
        flags: ModFlags::NONE,
        keyword_flags: KeywordFlags::NONE,
    }
}

const SHOCK: &[&str] = &["EnemyShockMagnitude"];
const CHILL: &[&str] = &["EnemyChillMagnitude"];
const NON_DAMAGING: &[&str] = &[
    "EnemyShockMagnitude",
    "EnemyChillMagnitude",
    "EnemyFreezeBuildup",
];

/// Magnitude phrases. The shock and chill magnitude lines apply to the enemy you hit.
pub(super) static AILMENT_NAMES: &[(&str, NameEntry)] = &[
    ("magnitude of shock", names(SHOCK)),
    ("magnitude of shock you inflict", names(SHOCK)),
    ("effect of lightning ailments", names(SHOCK)),
    ("magnitude of chill", names(CHILL)),
    ("magnitude of chill you inflict", names(CHILL)),
    ("chill effect", names(CHILL)),
    ("effect of cold ailments", names(CHILL)),
    ("effect of non-damaging ailments", names(NON_DAMAGING)),
    (
        "effect of non-damaging ailments you inflict",
        names(NON_DAMAGING),
    ),
    (
        "magnitude of non-damaging ailments you inflict",
        names(NON_DAMAGING),
    ),
];
