//! Lines about gems and skills in an item.

mod enchantments;
mod granted;
mod levels;
mod socketed;
mod socketed_triggers;
mod supports;
mod triggered;

use super::Special;

pub(super) static TABLES: &[&[Special]] = &[
    enchantments::ENCHANTMENTS,
    granted::GRANTED,
    levels::LEVELS,
    socketed::SOCKETED,
    socketed_triggers::SOCKETED_TRIGGERS,
    supports::SUPPORTS,
    triggered::TRIGGERED,
];
