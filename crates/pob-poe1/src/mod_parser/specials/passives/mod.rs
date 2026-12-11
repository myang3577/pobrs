//! Lines of keystones, masteries, and Ascendancy notables.

mod bloodlines;
mod duelist;
mod elementalist;
mod keystone_rules;
mod keystones;
mod marauder;
mod masteries;
mod ranger;
mod shadow;
mod templar;
mod witch;

use super::Special;

pub(super) static TABLES: &[&[Special]] = &[
    bloodlines::BLOODLINES,
    duelist::DUELIST,
    elementalist::ELEMENTALIST,
    keystone_rules::KEYSTONE_RULES,
    keystones::KEYSTONES,
    marauder::MARAUDER,
    masteries::MASTERIES,
    ranger::RANGER,
    shadow::SHADOW,
    templar::TEMPLAR,
    witch::WITCH,
];
