//! Name phrases of the magnitude and duration of ailments (`ModParser.lua:790`, `810`, `818-851`).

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

/// Magnitude and duration phrases. The lines for the enemy apply to the enemy you hit.
pub(super) static AILMENT_NAMES: &[(&str, NameEntry)] = &[
    ("shock duration", names(&["EnemyShockDuration"])),
    (
        "duration of shocks you inflict",
        names(&["EnemyShockDuration"]),
    ),
    ("shock duration on you", names(&["SelfShockDuration"])),
    ("freeze duration", names(&["EnemyFreezeDuration"])),
    (
        "duration of freezes you inflict",
        names(&["EnemyFreezeDuration"]),
    ),
    ("freeze duration on you", names(&["SelfFreezeDuration"])),
    ("chill duration", names(&["EnemyChillDuration"])),
    (
        "duration of chills you inflict",
        names(&["EnemyChillDuration"]),
    ),
    ("chill duration on you", names(&["SelfChillDuration"])),
    ("ignite duration", names(&["EnemyIgniteDuration"])),
    (
        "duration of ignites you inflict",
        names(&["EnemyIgniteDuration"]),
    ),
    ("ignite duration on you", names(&["SelfIgniteDuration"])),
    ("duration of ignite on you", names(&["SelfIgniteDuration"])),
    ("chill duration on enemies", names(&["EnemyChillDuration"])),
    (
        "freeze duration on enemies",
        names(&["EnemyFreezeDuration"]),
    ),
    ("shock duration on enemies", names(&["EnemyShockDuration"])),
    (
        "ignite duration on enemies",
        names(&["EnemyIgniteDuration"]),
    ),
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
