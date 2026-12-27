//! The totals of `PoE` 2. A character has 2 life for each strength, and 2 mana for each
//! intelligence.

use super::{self as shared, Total, life, mana};

pub(super) const TOTALS: [Total; 8] = [
    life(&[
        ("# to maximum life", 1.0),
        ("# to strength", 2.0),
        ("# to strength and dexterity", 2.0),
        ("# to strength and intelligence", 2.0),
        ("# to all attributes", 2.0),
    ]),
    shared::ELEMENTAL_RESISTANCE,
    shared::CHAOS_RESISTANCE,
    shared::STRENGTH,
    shared::DEXTERITY,
    shared::INTELLIGENCE,
    mana(&[
        ("# to maximum mana", 1.0),
        ("# to intelligence", 2.0),
        ("# to strength and intelligence", 2.0),
        ("# to dexterity and intelligence", 2.0),
        ("# to all attributes", 2.0),
    ]),
    shared::ENERGY_SHIELD,
];
