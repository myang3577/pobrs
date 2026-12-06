//! Whole-line specials for critical strike chance and enemy critical strikes.

use pob_core::mod_db::{Mod, ModTag, ModType, PerStatTag};

use super::super::pipeline::wrap_aura_mod;
use super::super::scan::Captures;
use super::super::special::{Build, num};

fn per_attribute(attribute: &str) -> ModTag {
    ModTag::PerStat(PerStatTag {
        stat: attribute.to_owned(),
        ..PerStatTag::default()
    })
}

/// The lower of Strength and Intelligence scales the chance (`ModParser.lua:2962`).
fn per_lowest_of_strength_and_intelligence(c: &Captures) -> Vec<Mod> {
    vec![
        Mod::number("CritChance", ModType::Inc, num(c))
            .with_tag(per_attribute("Str"))
            .with_tag(ModTag::condition("IntHigherThanStr")),
        Mod::number("CritChance", ModType::Inc, num(c))
            .with_tag(per_attribute("Int"))
            .with_tag(ModTag::not_condition("IntHigherThanStr")),
    ]
}

fn enemies_never_crit(_: &Captures) -> Vec<Mod> {
    ["NeverCrit", "Condition:NeverCrit"]
        .iter()
        .map(|name| wrap_aura_mod(Mod::flag(name), "EnemyModifier", false, Vec::new()))
        .collect()
}

/// Enemies with `condition` never crit, as an `EnemyModifier` (`ModParser.lua:3660`).
fn enemies_never_crit_when(condition: &str) -> Vec<Mod> {
    ["NeverCrit", "Condition:NeverCrit"]
        .iter()
        .map(|name| {
            let inner = Mod::flag(name).with_tag(ModTag::condition(condition));
            wrap_aura_mod(inner, "EnemyModifier", false, Vec::new())
        })
        .collect()
}

pub(in crate::mod_parser) static CRITICAL_STRIKE_SPECIALS: &[(&str, Build)] = &[
    ("your hits are always critical strikes", |_| {
        vec![Mod::number("CritChance", ModType::Override, 100.0)]
    }),
    (
        "#% increased critical strike chance per point of strength or intelligence, whichever is lower",
        per_lowest_of_strength_and_intelligence,
    ),
    (
        "hits have #% increased critical strike chance against you",
        |c| vec![Mod::number("EnemyCritChance", ModType::Inc, num(c))],
    ),
    (
        "nearby enemies cannot deal critical strikes",
        enemies_never_crit,
    ),
    (
        "nearby enemies never deal critical strikes",
        enemies_never_crit,
    ),
    (
        "enemies poisoned by you cannot deal critical strikes",
        |_| enemies_never_crit_when("Poisoned"),
    ),
    ("marked enemy cannot deal critical strikes", |_| {
        enemies_never_crit_when("Marked")
    }),
    (
        "critical strikes penetrate #% of enemy elemental resistances while affected by zealotry",
        |c| {
            vec![
                Mod::number("ElementalPenetration", ModType::Base, num(c))
                    .with_tag(ModTag::condition("CriticalStrike"))
                    .with_tag(ModTag::condition("AffectedByZealotry")),
            ]
        },
    ),
    (
        "critical strikes ignore enemy monster elemental resistances",
        |_| {
            vec![
                Mod::flag("IgnoreElementalResistances")
                    .with_tag(ModTag::condition("CriticalStrike")),
            ]
        },
    ),
    (
        "non-critical strikes penetrate #% of enemy elemental resistances",
        |c| {
            vec![
                Mod::number("ElementalPenetration", ModType::Base, num(c))
                    .with_tag(ModTag::not_condition("CriticalStrike")),
            ]
        },
    ),
];
