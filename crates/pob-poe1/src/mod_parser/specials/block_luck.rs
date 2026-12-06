//! Whole-line specials for lucky and unlucky block chances (`ModParser.lua:4236-4247`).

use pob_core::mod_db::{Mod, ModTag};

use super::super::scan::Captures;
use super::super::special::Build;

const ATTACK_BLOCKS: [&str; 2] = ["BlockChance", "ProjectileBlockChance"];
const SPELL_BLOCKS: [&str; 2] = ["SpellBlockChance", "SpellProjectileBlockChance"];

fn flags(kinds: &[&[&str]], suffix: &str) -> Vec<Mod> {
    kinds
        .iter()
        .flat_map(|names| names.iter())
        .map(|name| Mod::flag(&format!("{name}{suffix}")))
        .collect()
}

fn all_lucky(_: &Captures) -> Vec<Mod> {
    flags(&[&ATTACK_BLOCKS, &SPELL_BLOCKS], "IsLucky")
}

fn all_unlucky(_: &Captures) -> Vec<Mod> {
    flags(&[&ATTACK_BLOCKS, &SPELL_BLOCKS], "IsUnlucky")
}

fn attack_lucky(_: &Captures) -> Vec<Mod> {
    flags(&[&ATTACK_BLOCKS], "IsLucky")
}

fn attack_unlucky(_: &Captures) -> Vec<Mod> {
    flags(&[&ATTACK_BLOCKS], "IsUnlucky")
}

fn spell_lucky(_: &Captures) -> Vec<Mod> {
    flags(&[&SPELL_BLOCKS], "IsLucky")
}

fn spell_unlucky(_: &Captures) -> Vec<Mod> {
    flags(&[&SPELL_BLOCKS], "IsUnlucky")
}

fn lucky_if_blocked_recently(_: &Captures) -> Vec<Mod> {
    flags(&[&ATTACK_BLOCKS, &SPELL_BLOCKS], "IsLucky")
        .into_iter()
        .map(|flag| flag.with_tag(ModTag::condition("BlockedRecently")))
        .collect()
}

pub(in crate::mod_parser) const BLOCK_LUCK_SPECIALS: &[(&str, Build)] = &[
    ("chance to block is lucky", all_lucky),
    ("your chance to block is lucky", all_lucky),
    ("chance to block is unlucky", all_unlucky),
    ("your chance to block is unlucky", all_unlucky),
    ("chance to block attack damage is lucky", attack_lucky),
    ("your chance to block attack damage is lucky", attack_lucky),
    ("chance to block attack damage is unlucky", attack_unlucky),
    (
        "your chance to block attack damage is unlucky",
        attack_unlucky,
    ),
    ("chance to block spell damage is lucky", spell_lucky),
    ("your chance to block spell damage is lucky", spell_lucky),
    ("chance to block spell damage is unlucky", spell_unlucky),
    (
        "your chance to block spell damage is unlucky",
        spell_unlucky,
    ),
    (
        "chance to block attack or spell damage is lucky if you've blocked recently",
        lucky_if_blocked_recently,
    ),
    (
        "lightning damage with non-critical strikes is lucky",
        |_| vec![Mod::flag("LightningNoCritLucky")],
    ),
];
