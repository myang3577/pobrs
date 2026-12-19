//! The modifiers of a cell breakdown of both builds (`CompareCalcsHelpers.DrawCalcsTooltip`):
//! those that both builds have, and those of one build only.

use std::cmp::Ordering;
use std::collections::{HashMap, HashSet};

use pob_build::BreakdownEntry;
use pob_core::mod_db::ModType;

/// A modifier of both builds, with the entry of each.
#[derive(Debug, Clone, PartialEq)]
pub struct CommonMod {
    /// Entry of the active build.
    pub primary: BreakdownEntry,
    /// Entry of the compared build.
    pub compared: BreakdownEntry,
}

/// The modifiers of both builds. Each list is in the order of its values, highest first.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ModGroups {
    /// Modifiers of both builds.
    pub common: Vec<CommonMod>,
    /// Modifiers of the active build only.
    pub primary_only: Vec<BreakdownEntry>,
    /// Modifiers of the compared build only.
    pub compared_only: Vec<BreakdownEntry>,
}

/// The key that matches a modifier between two builds (`ModRowKey`).
fn mod_key(entry: &BreakdownEntry) -> (&str, &str, ModType) {
    (&entry.source, &entry.mod_name, entry.mod_type)
}

fn by_value(left: &BreakdownEntry, right: &BreakdownEntry) -> Ordering {
    right.value.total_cmp(&left.value)
}

/// Splits the modifiers of both builds by source, name, and type.
#[must_use]
pub fn group_mods(primary: &[BreakdownEntry], compared: &[BreakdownEntry]) -> ModGroups {
    let compared_by_key: HashMap<_, _> = compared
        .iter()
        .map(|entry| (mod_key(entry), entry))
        .collect();
    let primary_keys: HashSet<_> = primary.iter().map(mod_key).collect();
    let mut common: Vec<CommonMod> = primary
        .iter()
        .filter_map(|entry| {
            compared_by_key.get(&mod_key(entry)).map(|other| CommonMod {
                primary: entry.clone(),
                compared: (*other).clone(),
            })
        })
        .collect();
    common.sort_by(|left, right| by_value(&left.primary, &right.primary));
    let only = |entries: &[BreakdownEntry], keep: &dyn Fn(&BreakdownEntry) -> bool| {
        let mut kept: Vec<_> = entries
            .iter()
            .filter(|entry| keep(entry))
            .cloned()
            .collect();
        kept.sort_by(by_value);
        kept
    };
    ModGroups {
        common,
        primary_only: only(primary, &|entry| {
            !compared_by_key.contains_key(&mod_key(entry))
        }),
        compared_only: only(compared, &|entry| !primary_keys.contains(&mod_key(entry))),
    }
}

/// The short name of a modifier type in its badge.
#[must_use]
pub const fn mod_type_label(mod_type: ModType) -> &'static str {
    match mod_type {
        ModType::Base => "Base",
        ModType::Flag => "Flag",
        ModType::Inc => "Inc",
        ModType::List => "List",
        ModType::Max => "Max",
        ModType::Min => "Min",
        ModType::More => "More",
        ModType::Override => "Override",
    }
}

/// `value` with grouped thousands and at most 4 decimals.
fn plain_number(value: f64) -> String {
    let rounded = (value * 10_000.0).round() / 10_000.0;
    let text = format!("{:.4}", rounded.abs());
    let (whole, fraction) = text.split_once('.').unwrap_or((&text, ""));
    let fraction = fraction.trim_end_matches('0');
    let mut grouped = String::new();
    for (index, digit) in whole.chars().enumerate() {
        if index > 0 && (whole.len() - index).is_multiple_of(3) {
            grouped.push(',');
        }
        grouped.push(digit);
    }
    let sign = if rounded < 0.0 { "-" } else { "" };
    if fraction.is_empty() {
        format!("{sign}{grouped}")
    } else {
        format!("{sign}{grouped}.{fraction}")
    }
}

fn signed(value: f64) -> String {
    if value > 0.0 {
        format!("+{}", plain_number(value))
    } else {
        plain_number(value)
    }
}

/// The contribution of a modifier as the breakdown shows it, by its type.
#[must_use]
pub fn entry_value(mod_type: ModType, value: f64) -> String {
    match mod_type {
        ModType::Inc | ModType::More => format!("{}%", signed(value)),
        ModType::Base => signed(value),
        ModType::Override => format!("= {}", plain_number(value)),
        ModType::Flag | ModType::List | ModType::Max | ModType::Min => plain_number(value),
    }
}

/// The value of a common modifier: one value, or the value of each build when they differ.
#[must_use]
pub fn common_value(common: &CommonMod) -> String {
    let own = entry_value(common.primary.mod_type, common.primary.value);
    let other = entry_value(common.compared.mod_type, common.compared.value);
    if own == other {
        own
    } else {
        format!("{own} / {other}")
    }
}
