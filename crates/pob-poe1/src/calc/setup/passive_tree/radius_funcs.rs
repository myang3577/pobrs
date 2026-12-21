//! Radius jewel lines (`jewelOtherFuncs`, `jewelSelfFuncs`, `jewelSelfUnallocFuncs`, and
//! `jewelThresholdFuncs` in `ModParser.lua`).

use pob_core::mod_db::{Mod, ModFlags, ModType, ModValue};
use pob_data_gen::tree::NodeKind;

use super::radius_resist;
use super::radius_tables::{PER_STAT_ALLOCATED, PER_STAT_UNALLOCATED, PerStatRow};
use crate::calc::buffs::decode_aura_entry;
use crate::mod_parser::ModParser;

/// When a radius function runs (`type` of the `JewelFunc` entry).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Kind {
    /// Changes the mods of every node in radius.
    Other,
    /// Counts the allocated nodes in radius.
    SelfAllocated,
    /// Counts the unallocated nodes in radius.
    SelfUnallocated,
    /// Counts all nodes in radius.
    Threshold,
}

/// Radius function of one jewel line.
#[derive(Debug, Clone)]
pub(super) enum Func {
    /// Adds modifiers to the nodes in radius.
    Grant { mods: Vec<Mod>, sockets: bool },
    /// Moves modifiers of the nodes in radius to another stat (`getSimpleConv`).
    Convert(Convert),
    /// Removes the modifiers of the nodes of one kind in radius.
    GrantNothing {
        kind: NodeKind,
        only_allocated: bool,
    },
    /// Adds modifiers to the jewel per attribute of the nodes in radius (`getPerStat`).
    PerStat(PerStat),
    /// Adds modifiers to the jewel if the nodes in radius have enough of the attributes.
    Threshold { attributes: String, mods: Vec<Mod> },
    /// Grants the modifiers of the unallocated nodes of one kind in radius.
    UnallocatedBonuses(NodeKind),
    /// Adds `PassiveSkillEffect` INC to the non-keystone nodes in radius, or only to tattoos.
    PassiveEffect { inc: f64, tattoos_only: bool },
    /// Counts the attributes of the allocated nodes in radius of a jewel without another function
    /// (the default function of `CalcSetup.lua`). It changes nothing.
    Tally,
}

/// Arguments of `getSimpleConv`.
#[derive(Debug, Clone)]
pub(super) struct Convert {
    pub(super) sources: &'static [&'static str],
    pub(super) dest: &'static str,
    pub(super) mod_type: ModType,
    /// Type of the modifiers that are read, besides `mod_type` (`srcType`).
    pub(super) source_type: ModType,
    pub(super) remove: bool,
    pub(super) factor: Option<f64>,
}

/// Arguments of `getPerStat`.
#[derive(Debug, Clone)]
pub(super) struct PerStat {
    pub(super) dest: &'static str,
    pub(super) mod_type: ModType,
    pub(super) flags: ModFlags,
    pub(super) stats: &'static [&'static str],
    pub(super) factor: f64,
    pub(super) unallocated: bool,
}

impl Func {
    /// Returns when the function runs.
    pub(super) const fn kind(&self) -> Kind {
        match self {
            Self::PerStat(per) if !per.unallocated => Kind::SelfAllocated,
            Self::Tally => Kind::SelfAllocated,
            Self::PerStat(_) | Self::UnallocatedBonuses(_) => Kind::SelfUnallocated,
            Self::Threshold { .. } => Kind::Threshold,
            Self::Grant { .. }
            | Self::Convert(_)
            | Self::GrantNothing { .. }
            | Self::PassiveEffect { .. } => Kind::Other,
        }
    }
}

/// Splits a leading number, with an optional plus sign, from a line.
fn leading_number(text: &str) -> Option<(f64, &str)> {
    let body = text.strip_prefix('+').unwrap_or(text);
    let end = body
        .find(|c: char| !(c.is_ascii_digit() || c == '.'))
        .unwrap_or(body.len());
    Some((body.get(..end)?.parse().ok()?, body.get(end..)?))
}

fn grant(mods: Vec<Mod>) -> Func {
    Func::Grant {
        mods,
        sockets: false,
    }
}

/// "Passive Skills in Radius also grant ..." lines. They skip keystones and sockets.
fn parse_also_grant(rest: &str) -> Option<Func> {
    let (value, text) = leading_number(rest)?;
    let one = |name: &str, mod_type| Some(grant(vec![Mod::number(name, mod_type, value)]));
    match text {
        "% increased evasion rating" => one("Evasion", ModType::Inc),
        "% increased armour" => one("Armour", ModType::Inc),
        "% increased energy shield" => one("EnergyShield", ModType::Inc),
        "% increased global critical strike chance" => one("CritChance", ModType::Inc),
        " to strength" => one("Str", ModType::Base),
        " to dexterity" => one("Dex", ModType::Base),
        " to intelligence" => one("Int", ModType::Base),
        " to maximum life" => one("Life", ModType::Base),
        " to maximum mana" => one("Mana", ModType::Base),
        "% to chaos resistance" => one("ChaosResist", ModType::Base),
        " to all attributes" => Some(grant(
            ["Str", "Dex", "Int", "All"]
                .map(|name| Mod::number(name, ModType::Base, value))
                .to_vec(),
        )),
        _ => {
            let kind = text.strip_prefix("% increased ")?.strip_suffix(" damage")?;
            if !kind.bytes().all(|b| b.is_ascii_lowercase()) || kind.is_empty() {
                return None;
            }
            let mut name = kind.to_owned();
            name[..1].make_ascii_uppercase();
            one(&format!("{name}Damage"), ModType::Inc)
        }
    }
}

fn parse_unarmed_speed(rest: &str) -> Option<Func> {
    let (value, text) = leading_number(rest)?;
    (text == "% increased unarmed attack speed with melee skills").then(|| {
        let mut speed = Mod::number("Speed", ModType::Inc, value);
        speed.flags = ModFlags::UNARMED | ModFlags::ATTACK | ModFlags::MELEE;
        Func::Grant {
            mods: vec![speed],
            sockets: true,
        }
    })
}

/// Attribute transforms: line, source, and destination.
const ATTRIBUTE_CONVERSIONS: [(&str, &str, &str); 6] = [
    (
        "strength from passives in radius is transformed to dexterity",
        "Str",
        "Dex",
    ),
    (
        "dexterity from passives in radius is transformed to strength",
        "Dex",
        "Str",
    ),
    (
        "strength from passives in radius is transformed to intelligence",
        "Str",
        "Int",
    ),
    (
        "intelligence from passives in radius is transformed to strength",
        "Int",
        "Str",
    ),
    (
        "dexterity from passives in radius is transformed to intelligence",
        "Dex",
        "Int",
    ),
    (
        "intelligence from passives in radius is transformed to dexterity",
        "Int",
        "Dex",
    ),
];

fn parse_attribute_conversion(line: &str) -> Option<Func> {
    let &(_, source, dest) = ATTRIBUTE_CONVERSIONS.iter().find(|row| row.0 == line)?;
    Some(Func::Convert(Convert {
        sources: ATTRIBUTES.iter().find(|s| s[0] == source)?,
        dest,
        mod_type: ModType::Base,
        source_type: ModType::Base,
        remove: true,
        factor: None,
    }))
}

static ATTRIBUTES: [[&str; 1]; 3] = [["Str"], ["Dex"], ["Int"]];

fn inc_conversion(
    sources: &'static [&'static str],
    dest: &'static str,
    factor: Option<f64>,
) -> Func {
    Func::Convert(Convert {
        sources,
        dest,
        mod_type: ModType::Inc,
        source_type: ModType::Inc,
        remove: true,
        factor,
    })
}

const OTHER_DAMAGE: &[&str] = &[
    "PhysicalDamage",
    "ColdDamage",
    "LightningDamage",
    "ChaosDamage",
    "ElementalDamage",
];

fn parse_inc_conversion(line: &str) -> Option<Func> {
    const PREFIX: &str = "increases and reductions to ";
    let rest = line.strip_prefix(PREFIX)?;
    let fixed: [(&str, &'static [&'static str], &'static str); 5] = [
        (
            "life in radius are transformed to apply to energy shield",
            &["Life"],
            "EnergyShield",
        ),
        (
            "evasion rating in radius are transformed to apply to armour",
            &["Evasion"],
            "Armour",
        ),
        (
            "physical damage in radius are transformed to apply to cold damage",
            &["PhysicalDamage"],
            "ColdDamage",
        ),
        (
            "cold damage in radius are transformed to apply to physical damage",
            &["ColdDamage"],
            "PhysicalDamage",
        ),
        (
            "other damage types in radius are transformed to apply to fire damage",
            OTHER_DAMAGE,
            "FireDamage",
        ),
    ];
    if let Some((_, srcs, dst)) = fixed.iter().find(|(text, ..)| *text == rest) {
        return Some(inc_conversion(srcs, dst, None));
    }
    let scaled: [(&str, &'static [&'static str], &'static str); 2] = [
        (
            "energy shield in radius are transformed to apply to armour at ",
            &["EnergyShield"],
            "Armour",
        ),
        (
            "life in radius are transformed to apply to mana at ",
            &["Life"],
            "Mana",
        ),
    ];
    scaled.iter().find_map(|(head, srcs, dst)| {
        let (percent, tail) = leading_number(rest.strip_prefix(head)?)?;
        (tail == "% of their value").then(|| inc_conversion(srcs, dst, Some(percent / 100.0)))
    })
}

fn parse_grant_nothing(line: &str) -> Option<Func> {
    let (kind, only_allocated) = match line {
        "notable passive skills in radius grant nothing" => (NodeKind::Notable, false),
        "allocated small passive skills in radius grant nothing" => (NodeKind::Normal, true),
        "allocated notable passive skills in radius grant nothing" => (NodeKind::Notable, true),
        _ => return None,
    };
    Some(Func::GrantNothing {
        kind,
        only_allocated,
    })
}

/// "N% increased effect of non-Keystone Passive Skills in Radius" and the tattoo variant.
fn parse_passive_effect(line: &str) -> Option<Func> {
    let (inc, text) = leading_number(line)?;
    let tattoos_only = match text {
        "% increased effect of non-keystone passive skills in radius" => false,
        "% increased effect of tattoos in radius" => true,
        _ => return None,
    };
    Some(Func::PassiveEffect { inc, tattoos_only })
}

fn parse_per_stat(line: &str) -> Option<Func> {
    let find = |rows: &[PerStatRow], unallocated| {
        rows.iter()
            .find(|row| row.0 == line)
            .map(|&(_, dest, mod_type, flags, stats, factor)| {
                Func::PerStat(PerStat {
                    dest,
                    mod_type,
                    flags,
                    stats,
                    factor,
                    unallocated,
                })
            })
    };
    find(PER_STAT_ALLOCATED, false).or_else(|| find(PER_STAT_UNALLOCATED, true))
}

fn parse_threshold(line: &str, parser: &ModParser) -> Option<Func> {
    if !line.contains("in radius") {
        return None;
    }
    let mut counted = None;
    let mut mods = Vec::new();
    for m in parser.parse_line(line).mods {
        if m.name == "JewelThreshold"
            && let ModValue::ListEntry(entry) = &m.value
            && let Some(ModValue::Text(attributes)) = entry.get("attributes")
            && let Some((inner, _, _)) = decode_aura_entry(&m.value)
        {
            counted = Some(attributes.clone());
            mods.push(inner);
        }
    }
    let attributes = counted?;
    Some(Func::Threshold { attributes, mods })
}

/// Parses one jewel line into a radius function, or `None` for any other line.
pub(super) fn parse(line: &str, parser: &ModParser) -> Option<Func> {
    let line = line.trim().to_lowercase();
    let line = line.as_str();
    if let Some(rest) = line.strip_prefix("passive skills in radius also grant: ") {
        return parse_unarmed_speed(rest);
    }
    if let Some(rest) = line.strip_prefix("passive skills in radius also grant ") {
        return parse_also_grant(rest);
    }
    match line {
        "grants all bonuses of unallocated small passive skills in radius" => {
            return Some(Func::UnallocatedBonuses(NodeKind::Normal));
        }
        "grants all bonuses of unallocated notable passive skills in radius" => {
            return Some(Func::UnallocatedBonuses(NodeKind::Notable));
        }
        _ => {}
    }
    parse_attribute_conversion(line)
        .or_else(|| parse_inc_conversion(line))
        .or_else(|| parse_grant_nothing(line))
        .or_else(|| parse_passive_effect(line))
        .or_else(|| radius_resist::parse(line))
        .or_else(|| parse_per_stat(line))
        .or_else(|| parse_threshold(line, parser))
}
