//! Whole-line specials for enemy-conditional accuracy (`ModParser.lua:2513-2516, 5409-5411`).

use pob_core::mod_db::{Mod, ModTag, ModType};

use super::super::special::{Build, num};

fn accuracy_vs_enemy(mod_type: ModType, value: f64, tag: ModTag) -> Vec<Mod> {
    vec![Mod::number("AccuracyVsEnemy", mod_type, value).with_tag(tag)]
}

fn enemy_cond(var: &str) -> ModTag {
    ModTag::ActorCondition {
        actor: Some("enemy".to_owned()),
        var: Some(var.to_owned()),
        neg: false,
    }
}

pub(in crate::mod_parser) const ACCURACY_SPECIALS: &[(&str, Build)] = &[
    ("#% increased accuracy rating at close range", |c| {
        accuracy_vs_enemy(ModType::Inc, num(c), ModTag::condition("AtCloseRange"))
    }),
    ("#% more accuracy rating at close range", |c| {
        accuracy_vs_enemy(ModType::More, num(c), ModTag::condition("AtCloseRange"))
    }),
    ("#% increased accuracy rating against unique enemies", |c| {
        accuracy_vs_enemy(ModType::Inc, num(c), enemy_cond("RareOrUnique"))
    }),
    ("#% more accuracy rating against unique enemies", |c| {
        accuracy_vs_enemy(ModType::More, num(c), enemy_cond("RareOrUnique"))
    }),
    ("#% increased accuracy rating against marked enemy", |c| {
        accuracy_vs_enemy(ModType::Inc, num(c), enemy_cond("Marked"))
    }),
    ("#% more accuracy rating against marked enemy", |c| {
        accuracy_vs_enemy(ModType::More, num(c), enemy_cond("Marked"))
    }),
    ("+# to accuracy against bleeding enemies", |c| {
        accuracy_vs_enemy(ModType::Base, num(c), enemy_cond("Bleeding"))
    }),
];
