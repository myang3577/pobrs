//! Whole-line specials for damaging ailment stacking, base duration, and fire-only damage.

use pob_core::mod_db::{Mod, ModType};

use super::super::scan::Captures;
use super::super::special::{Build, deal_no_non, num};
use super::super::tables::damage_type;

fn additional_ignite(_: &Captures) -> Vec<Mod> {
    vec![
        Mod::flag("IgniteCanStack"),
        Mod::number("IgniteStacks", ModType::Base, 1.0),
    ]
}

/// Base duration of an ailment with a fixed base duration (`ModParser.lua:3785`).
fn base_ailment_duration(c: &Captures) -> Vec<Mod> {
    let name = match c.texts.first().map(String::as_str) {
        Some("bleeding" | "bleed") => "BleedDurationBase",
        Some("ignite") => "IgniteDurationBase",
        Some("poison") => "PoisonDurationBase",
        _ => return Vec::new(),
    };
    vec![Mod::number(name, ModType::Override, num(c))]
}

fn deals_only(c: &Captures) -> Vec<Mod> {
    let kept = c.texts.first().and_then(|word| damage_type(word));
    kept.map_or_default(|kind| deal_no_non(&[kind]))
}

pub(in crate::mod_parser) const AILMENT_SPECIALS: &[(&str, Build)] = &[
    (
        "you can inflict an additional ignite on an enemy",
        additional_ignite,
    ),
    (
        "you can inflict an additional ignite on each enemy",
        additional_ignite,
    ),
    ("base @ duration is # second", base_ailment_duration),
    ("base @ duration is # seconds", base_ailment_duration),
    ("cannot deal non-@ damage", deals_only),
];
