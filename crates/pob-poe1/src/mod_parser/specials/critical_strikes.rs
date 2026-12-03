//! Whole-line specials for critical strike chance.

use pob_core::mod_db::{Mod, ModTag, ModType, PerStatTag};

use super::super::scan::Captures;
use super::super::special::num;

type Build = fn(&Captures) -> Vec<Mod>;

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

pub(in crate::mod_parser) static CRITICAL_STRIKE_SPECIALS: &[(&str, Build)] = &[
    ("your hits are always critical strikes", |_| {
        vec![Mod::number("CritChance", ModType::Override, 100.0)]
    }),
    (
        "#% increased critical strike chance per point of strength or intelligence, whichever is lower",
        per_lowest_of_strength_and_intelligence,
    ),
];
