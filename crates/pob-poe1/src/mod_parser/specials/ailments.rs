//! Whole-line specials for damaging ailment stacking, base duration, and fire-only damage.

use pob_core::mod_db::{Mod, ModTag, ModType};

use super::super::pipeline::wrap_aura_mod;
use super::super::scan::Captures;
use super::super::special::{Build, deals_only, num};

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

/// The enemy is blinded while the player has hit recently.
fn blind_enemies_on_hit(_: &Captures) -> Vec<Mod> {
    vec![wrap_aura_mod(
        Mod::flag("Condition:Blinded"),
        "EnemyModifier",
        false,
        vec![ModTag::condition("HitRecently")],
    )]
}

fn blinded_nearby_enemies(_: &Captures) -> Vec<Mod> {
    vec![wrap_aura_mod(
        Mod::flag("Condition:Blinded"),
        "EnemyModifier",
        false,
        Vec::new(),
    )]
}

fn scorched_nearby_enemies(_: &Captures) -> Vec<Mod> {
    vec![
        wrap_aura_mod(
            Mod::flag("Condition:Scorched"),
            "EnemyModifier",
            false,
            Vec::new(),
        ),
        Mod::number("ScorchBase", ModType::Base, 10.0),
    ]
}

/// Blind effect applies to the enemy that is blinded (`ModParser.lua:2278`).
fn blind_effect(c: &Captures) -> Vec<Mod> {
    vec![wrap_aura_mod(
        Mod::number("BlindEffect", ModType::Inc, num(c)),
        "EnemyModifier",
        false,
        Vec::new(),
    )]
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
    ("blind enemies on hit", blind_enemies_on_hit),
    ("#% increased blind effect", blind_effect),
    (
        "#% increased effect of blind from melee weapons",
        blind_effect,
    ),
    ("nearby enemies are blinded", blinded_nearby_enemies),
    (
        "enemies within # metres are blinded",
        blinded_nearby_enemies,
    ),
    (
        "enemies within # metres are scorched",
        scorched_nearby_enemies,
    ),
];
