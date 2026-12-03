//! Name phrases of flask and charm charges (`ModParser.lua:946-964`).

use super::tables::NameEntry;
use pob_core::mod_db::{KeywordFlags, ModFlags};

const fn n(names: &'static [&'static str]) -> NameEntry {
    NameEntry {
        names,
        flags: ModFlags::NONE,
        keyword_flags: KeywordFlags::NONE,
    }
}

/// Charge phrases. "charges gained" must stay apart from the maximum "charges".
pub(super) static FLASK_CHARGE_NAMES: &[(&str, NameEntry)] = &[
    ("charges", n(&["FlaskCharges"])),
    ("extra charges", n(&["FlaskCharges"])),
    ("maximum charges", n(&["FlaskCharges"])),
    ("charges gained", n(&["FlaskChargesGained"])),
    ("charges per use", n(&["FlaskChargesUsed"])),
    ("charges used", n(&["FlaskChargesUsed"])),
    ("flask charges used", n(&["FlaskChargesUsed"])),
    (
        "flask charges used from life flasks",
        n(&["LifeFlaskChargesUsed"]),
    ),
    (
        "flask charges used from mana flasks",
        n(&["ManaFlaskChargesUsed"]),
    ),
    ("charm charges used", n(&["CharmChargesUsed"])),
    ("flask charges gained", n(&["FlaskChargesGained"])),
    ("life flask charges gained", n(&["LifeFlaskChargesGained"])),
    ("mana flask charges gained", n(&["ManaFlaskChargesGained"])),
    (
        "flask and charm charges gained",
        n(&["CharmChargesGained", "FlaskChargesGained"]),
    ),
    ("charge recovery", n(&["FlaskChargeRecovery"])),
    ("charges per second", n(&["FlaskChargesGenerated"])),
];
