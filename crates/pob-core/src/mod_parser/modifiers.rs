//! Short constructors of modifiers for the parser tables.

use crate::mod_db::{Mod, ModType};

/// A `BASE` modifier.
#[must_use]
pub fn base(name: &str, value: f64) -> Mod {
    Mod::number(name, ModType::Base, value)
}

/// An `INC` modifier.
#[must_use]
pub fn inc(name: &str, value: f64) -> Mod {
    Mod::number(name, ModType::Inc, value)
}

/// A `MORE` modifier.
#[must_use]
pub fn more(name: &str, value: f64) -> Mod {
    Mod::number(name, ModType::More, value)
}

/// An `OVERRIDE` modifier, which replaces the value of `name`.
#[must_use]
pub fn over(name: &str, value: f64) -> Mod {
    Mod::number(name, ModType::Override, value)
}

/// A `MAX` modifier.
#[must_use]
pub fn max(name: &str, value: f64) -> Mod {
    Mod::number(name, ModType::Max, value)
}

/// A `FLAG` modifier.
#[must_use]
pub fn flag(name: &str) -> Mod {
    Mod::flag(name)
}
