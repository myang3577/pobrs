//! Lines about kinds of skills and single skills.

mod minions;
mod placed;
mod single;
mod summons;

use super::Special;

pub(super) static TABLES: &[&[Special]] = &[
    minions::MINIONS,
    placed::PLACED,
    single::SINGLE,
    summons::SUMMONS,
];
