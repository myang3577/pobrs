//! Whole-line specials for attribute bonuses, Intensity limits, and support effects.

use pob_core::mod_db::{Mod, ModType};

use super::super::scan::Captures;
use super::super::special::num;

type Build = fn(&Captures) -> Vec<Mod>;

fn intensity_limit(c: &Captures) -> Vec<Mod> {
    vec![Mod::number(
        "Multiplier:IntensityLimit",
        ModType::Base,
        num(c),
    )]
}

fn nightblade_elusive_effect(c: &Captures) -> Vec<Mod> {
    vec![Mod::number(
        "NightbladeSupportedElusiveEffect",
        ModType::Inc,
        num(c),
    )]
}

pub(in crate::mod_parser) static ATTRIBUTE_SPECIALS: &[(&str, Build)] = &[
    ("gain no inherent bonuses from attributes", |_| {
        vec![Mod::flag("NoAttributeBonuses")]
    }),
    ("gain no inherent bonuses from strength", |_| {
        vec![Mod::flag("NoStrengthAttributeBonuses")]
    }),
    ("gain no inherent bonuses from dexterity", |_| {
        vec![Mod::flag("NoDexterityAttributeBonuses")]
    }),
    ("gain no inherent bonuses from intelligence", |_| {
        vec![Mod::flag("NoIntelligenceAttributeBonuses")]
    }),
    (
        "skills supported by intensify have +# to maximum intensity",
        intensity_limit,
    ),
    (
        "skills supported by nightblade have #% increased effect of elusive",
        nightblade_elusive_effect,
    ),
    (
        "spells which can gain intensity have +# to maximum intensity",
        intensity_limit,
    ),
];
