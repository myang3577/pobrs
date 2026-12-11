//! Lines about buffs, debuffs, charges, and costs.

mod auras;
mod charges;
mod costs;
mod curses;
mod enemies;
mod scaling;
mod states;
mod warcries;

use super::Special;

pub(super) static TABLES: &[&[Special]] = &[
    auras::AURAS,
    charges::CHARGES,
    costs::COSTS,
    curses::CURSES,
    enemies::ENEMIES,
    scaling::SCALING,
    states::STATES,
    warcries::WARCRIES,
];
