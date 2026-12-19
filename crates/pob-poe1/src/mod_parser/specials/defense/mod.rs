//! Lines about the defenses and recovery of the player.

mod attributes;
mod curse_immunity;
mod immunity;
mod mitigation;
mod recovery;
mod suppression;

use super::Special;

pub(super) static TABLES: &[&[Special]] = &[
    attributes::ATTRIBUTES,
    curse_immunity::CURSE_IMMUNITY,
    immunity::IMMUNITY,
    mitigation::MITIGATION,
    recovery::RECOVERY,
    suppression::SUPPRESSION,
];
