//! Stats of the life flasks that other modifiers read.

use pob_core::mod_db::{Mod, ModDB, ModType};
use pob_data_gen::game_data::{FlaskStats, GameDataBundle};

use crate::calc::gear;
use crate::item::ParsedItem;
use crate::mod_parser::ModParser;

/// Records the recovery and the charges of a life flask.
pub(super) fn record(db: &mut ModDB<'_>, flask: &FlaskStats, quality: f64, mods: &[Mod]) {
    record_recovery(db, flask, quality, mods);
    let charges_add: f64 = mods
        .iter()
        .filter(|m| m.name == "FlaskCharges" && m.mod_type == ModType::Base && m.tags.is_empty())
        .filter_map(|m| m.value.as_number())
        .sum();
    record_highest(db, "LifeFlaskCharges", flask.charges_max + charges_add);
}

/// Records the recovery of a life flask in a disabled slot (`CalcSetup.lua:949-952`). Other flasks
/// have no effect there.
pub(super) fn record_disabled(
    db: &mut ModDB<'_>,
    parsed: &ParsedItem,
    data: &GameDataBundle,
    parser: &ModParser,
) {
    let base = parsed
        .base_name
        .as_deref()
        .and_then(|name| data.base_by_name(name));
    let flask = base.and_then(|def| def.flask.as_ref());
    if let Some(flask) = flask.filter(|flask| flask.life > 0.0 && flask.mana <= 0.0) {
        let mods = gear::item_mods_for(parsed, &format!("Flask:{}", parsed.name), parser);
        record_recovery(db, flask, f64::from(parsed.quality.unwrap_or(0)), &mods);
    }
}

fn record_recovery(db: &mut ModDB<'_>, flask: &FlaskStats, quality: f64, mods: &[Mod]) {
    let rec_inc: f64 = mods
        .iter()
        .filter(|m| m.name == "FlaskRecovery" && m.mod_type == ModType::Inc && m.tags.is_empty())
        .filter_map(|m| m.value.as_number())
        .sum();
    let life_total = flask.life * (1.0 + quality / 100.0) * (1.0 + rec_inc / 100.0);
    record_highest(db, "LifeFlaskRecovery", life_total);
}

fn record_highest(db: &mut ModDB<'_>, multiplier: &str, value: f64) {
    let highest = db.state.multipliers.get(multiplier).copied();
    db.state
        .set_multiplier(multiplier, highest.unwrap_or(0.0).max(value));
}
