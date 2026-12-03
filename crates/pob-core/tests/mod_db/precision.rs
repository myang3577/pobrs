//! `data.highPrecisionMods`: per-stat decimal places for `More` queries and scaling.

use pob_core::mod_db::{EvalConfig, Mod, ModDB, ModList, ModStore, ModType};

use super::support::{base, close, db_with, more};

#[test]
fn more_rounds_to_two_places_by_default() {
    let db = db_with(&[more("Reservation", 12.345)]);
    assert!(close(
        db.more(&["Reservation"], &EvalConfig::default()),
        1.12
    ));
}

#[test]
fn more_uses_configured_places() {
    let mut db = db_with(&[more("Reservation", 12.345), more("Other", 12.345)]);
    db.state
        .set_high_precision_mod("Reservation", ModType::More, 4);
    let cfg = EvalConfig::default();
    assert!(close(db.more(&["Reservation"], &cfg), 1.1234));
    // Other names keep the default.
    assert!(close(db.more(&["Other"], &cfg), 1.12));
    // The setting belongs to the type: a `Base` entry does not change `More`.
    let mut base_only = db_with(&[more("Reservation", 12.345)]);
    base_only
        .state
        .set_high_precision_mod("Reservation", ModType::Base, 4);
    assert!(close(base_only.more(&["Reservation"], &cfg), 1.12));
}

#[test]
fn more_precision_carries_to_later_names() {
    let mut db = db_with(&[more("A", 12.345), more("B", 12.345)]);
    db.state.set_high_precision_mod("A", ModType::More, 3);
    // As upstream, the precision stays for the names after the first high-precision one:
    // floor(1.12345 * 1000) / 1000 = 1.123, then floor(1.123 * 1.12345 * 1000) / 1000 = 1.261.
    assert!(close(db.more(&["A", "B"], &EvalConfig::default()), 1.261));
}

#[test]
fn more_reads_precision_from_the_parent_chain() {
    let mut parent = ModDB::new();
    parent
        .state
        .set_high_precision_mod("Reservation", ModType::More, 4);
    let mut child = ModList::with_parent(&parent);
    child.add_mod(more("Reservation", 12.345));
    assert!(close(
        child.more(&["Reservation"], &EvalConfig::default()),
        1.1234
    ));
}

#[test]
fn scale_add_list_uses_configured_places() {
    let mods = vec![base("Regen", 0.55), base("Whole", 3.0), base("Plain", 3.0)];
    let cfg = EvalConfig::default();

    let mut default = ModDB::new();
    default.scale_add_list(&mods, 1.5);
    // Fractions keep one place. Whole values truncate.
    assert!(close(default.sum(ModType::Base, &["Regen"], &cfg), 0.8));
    assert!(close(default.sum(ModType::Base, &["Whole"], &cfg), 4.0));

    let mut precise = ModDB::new();
    precise
        .state
        .set_high_precision_mod("Regen", ModType::Base, 3);
    precise
        .state
        .set_high_precision_mod("Whole", ModType::Base, 1);
    precise.scale_add_list(&mods, 1.5);
    assert!(close(precise.sum(ModType::Base, &["Regen"], &cfg), 0.825));
    assert!(close(precise.sum(ModType::Base, &["Whole"], &cfg), 4.5));
    assert!(close(precise.sum(ModType::Base, &["Plain"], &cfg), 4.0));

    let mut other_type = ModDB::new();
    other_type
        .state
        .set_high_precision_mod("Regen", ModType::Inc, 3);
    other_type.scale_add_list(&[Mod::number("Regen", ModType::Base, 0.55)], 1.5);
    assert!(close(other_type.sum(ModType::Base, &["Regen"], &cfg), 0.8));
}
