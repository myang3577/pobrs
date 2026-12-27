//! The totals of `PoE` 1. A character has 1 life for each 2 strength, and 1 mana for each 2
//! intelligence.

use super::{self as shared, Total, life, mana};

pub(super) const TOTALS: [Total; 8] = [
    life(&[
        ("# to maximum life", 1.0),
        ("# to strength", 0.5),
        ("# to strength and dexterity", 0.5),
        ("# to strength and intelligence", 0.5),
        ("# to all attributes", 0.5),
    ]),
    shared::ELEMENTAL_RESISTANCE,
    shared::CHAOS_RESISTANCE,
    shared::STRENGTH,
    shared::DEXTERITY,
    shared::INTELLIGENCE,
    mana(&[
        ("# to maximum mana", 1.0),
        ("# to intelligence", 0.5),
        ("# to strength and intelligence", 0.5),
        ("# to dexterity and intelligence", 0.5),
        ("# to all attributes", 0.5),
    ]),
    shared::ENERGY_SHIELD,
];
