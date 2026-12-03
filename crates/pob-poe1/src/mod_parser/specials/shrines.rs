//! Whole-line specials for shrine buffs.

use pob_core::mod_db::{Mod, ModTag};

use super::super::scan::Captures;
use super::capitalized_words;

type Build = fn(&Captures) -> Vec<Mod>;

/// Condition of a shrine buff: `lesser massive` becomes `Condition:LesserMassiveShrine`.
fn shrine_condition(name: &str) -> String {
    let words = capitalized_words(name);
    format!("Condition:{}Shrine", words.collect::<String>())
}

fn shrine_buff(c: &Captures) -> Vec<Mod> {
    vec![Mod::flag(&shrine_condition(&c.texts[0]))]
}

fn shrine_buff_without_flasks(c: &Captures) -> Vec<Mod> {
    vec![Mod::flag(&shrine_condition(&c.texts[0])).with_tag(ModTag::not_condition("UsingFlask"))]
}

pub(in crate::mod_parser) static SHRINE_SPECIALS: &[(&str, Build)] = &[
    ("you have * shrine buff", shrine_buff),
    (
        "you have * shrine buff while affected by no flasks",
        shrine_buff_without_flasks,
    ),
    (
        "players have * shrine buff while affected by no flasks",
        shrine_buff_without_flasks,
    ),
];
