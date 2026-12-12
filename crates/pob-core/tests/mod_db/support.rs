//! Shared helpers for the modifier engine tests.

use pob_core::mod_db::{EvalConfig, Mod, ModDB, ModFlags, ModStore, ModTag, ModType};

pub(crate) fn close(actual: f64, expected: f64) -> bool {
    (actual - expected).abs() < 1e-9
}

pub(crate) fn base(name: &str, value: f64) -> Mod {
    Mod::number(name, ModType::Base, value)
}

pub(crate) fn inc(name: &str, value: f64) -> Mod {
    Mod::number(name, ModType::Inc, value)
}

pub(crate) fn more(name: &str, value: f64) -> Mod {
    Mod::number(name, ModType::More, value)
}

pub(crate) fn cfg_flags(flags: ModFlags) -> EvalConfig {
    EvalConfig {
        flags,
        ..EvalConfig::default()
    }
}

pub(crate) fn db_with(mods: &[Mod]) -> ModDB<'static> {
    let mut db = ModDB::new();
    db.add_list(mods);
    db
}

/// Sums `Base` values of "X" for `tag`.
pub(crate) fn sum_with(db: &ModDB<'_>, cfg: &EvalConfig) -> f64 {
    db.sum(ModType::Base, &["X"], cfg)
}

/// A store with 10 `Base` "X" that has `tag`.
pub(crate) fn tagged(tag: ModTag) -> ModDB<'static> {
    db_with(&[base("X", 10.0).with_tag(tag)])
}
