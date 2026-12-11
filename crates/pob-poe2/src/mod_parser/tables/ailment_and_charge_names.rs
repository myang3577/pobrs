//! Name phrases of the magnitude and duration of ailments (`ModParser.lua:790`, `810`,
//! `818-851`), and of flask and charm charges (`ModParser.lua:946-964`).

use super::NameEntry;
use pob_core::mod_db::{KeywordFlags, ModFlags};

const fn names(names: &'static [&'static str]) -> NameEntry {
    NameEntry {
        names,
        flags: ModFlags::NONE,
        keyword_flags: KeywordFlags::NONE,
    }
}

/// `AilmentMagnitude` of the ailments that deal damage.
const DAMAGING_MAGNITUDE: NameEntry = NameEntry {
    names: &["AilmentMagnitude"],
    flags: ModFlags::NONE,
    keyword_flags: KeywordFlags::from_bits(
        KeywordFlags::POISON.bits() | KeywordFlags::BLEED.bits() | KeywordFlags::IGNITE.bits(),
    ),
};

const SHOCK: &[&str] = &["EnemyShockMagnitude"];
const CHILL: &[&str] = &["EnemyChillMagnitude"];
const NON_DAMAGING: &[&str] = &[
    "EnemyShockMagnitude",
    "EnemyChillMagnitude",
    "EnemyFreezeBuildup",
];

const SHOCK_CHANCE: &[&str] = &["EnemyShockChance"];
const FREEZE_CHANCE: &[&str] = &["EnemyFreezeChance"];
const IGNITE_CHANCE: &[&str] = &["EnemyIgniteChance"];

/// Magnitude and duration phrases. The lines for the enemy apply to the enemy you hit.
pub(in crate::mod_parser) static AILMENT_NAMES: &[(&str, NameEntry)] = &[
    ("shock duration", names(&["EnemyShockDuration"])),
    (
        "duration of shocks you inflict",
        names(&["EnemyShockDuration"]),
    ),
    (
        "duration of ignite, shock and chill on enemies",
        names(&[
            "EnemyShockDuration",
            "EnemyChillDuration",
            "EnemyIgniteDuration",
        ]),
    ),
    ("to shock", names(SHOCK_CHANCE)),
    ("shock chance", names(SHOCK_CHANCE)),
    ("chance to shock", names(SHOCK_CHANCE)),
    ("to freeze", names(FREEZE_CHANCE)),
    ("freeze chance", names(FREEZE_CHANCE)),
    ("chance to freeze", names(FREEZE_CHANCE)),
    ("to ignite", names(IGNITE_CHANCE)),
    ("ignite chance", names(IGNITE_CHANCE)),
    ("chance to ignite", names(IGNITE_CHANCE)),
    (
        "to freeze, shock and ignite",
        names(&["EnemyFreezeChance", "EnemyShockChance", "EnemyIgniteChance"]),
    ),
    ("flammability magnitude", names(IGNITE_CHANCE)),
    ("chance to inflict ailments", names(&["AilmentChance"])),
    (
        "chance to inflict elemental ailments",
        names(&["EnemyIgniteChance", "EnemyShockChance"]),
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
    ("magnitude of damaging ailments", DAMAGING_MAGNITUDE),
    (
        "magnitude of damaging ailments you inflict",
        DAMAGING_MAGNITUDE,
    ),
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

/// Charge phrases. "charges gained" must stay apart from the maximum "charges".
pub(in crate::mod_parser) static FLASK_CHARGE_NAMES: &[(&str, NameEntry)] = &[
    ("charges", names(&["FlaskCharges"])),
    ("extra charges", names(&["FlaskCharges"])),
    ("maximum charges", names(&["FlaskCharges"])),
    ("charges gained", names(&["FlaskChargesGained"])),
    ("charges per use", names(&["FlaskChargesUsed"])),
    ("charges used", names(&["FlaskChargesUsed"])),
    ("flask charges used", names(&["FlaskChargesUsed"])),
    (
        "flask charges used from life flasks",
        names(&["LifeFlaskChargesUsed"]),
    ),
    (
        "flask charges used from mana flasks",
        names(&["ManaFlaskChargesUsed"]),
    ),
    ("charm charges used", names(&["CharmChargesUsed"])),
    ("flask charges gained", names(&["FlaskChargesGained"])),
    (
        "life flask charges gained",
        names(&["LifeFlaskChargesGained"]),
    ),
    (
        "mana flask charges gained",
        names(&["ManaFlaskChargesGained"]),
    ),
    (
        "flask and charm charges gained",
        names(&["CharmChargesGained", "FlaskChargesGained"]),
    ),
    ("charge recovery", names(&["FlaskChargeRecovery"])),
    ("charges per second", names(&["FlaskChargesGenerated"])),
];
