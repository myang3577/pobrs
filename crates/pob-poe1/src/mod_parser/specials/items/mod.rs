//! Lines of items.

mod flasks;
mod jewels;
mod local;
mod quality;
mod thresholds;

use super::Special;

pub(super) static TABLES: &[&[Special]] = &[
    flasks::FLASKS,
    jewels::JEWELS,
    local::LOCAL,
    quality::QUALITY,
    thresholds::THRESHOLDS,
];
