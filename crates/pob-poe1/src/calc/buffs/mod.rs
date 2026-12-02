//! Gem effects: auras, reservation, `SkillStatMap` conversion, and flasks.

use std::collections::BTreeMap;

use pob_core::mod_db::{Mod, ModType, ModValue};

pub(super) mod auras;
pub(super) mod flasks;
pub(super) mod gems;
pub(super) mod reservation;
pub(super) mod skill_types;
pub(super) mod stat_map;

/// Returns true when two modifiers target the same stat, type, flags, and tags
/// (`compareModParams`).
pub(in crate::calc) fn same_mod_params(a: &Mod, b: &Mod) -> bool {
    a.name == b.name
        && a.mod_type == b.mod_type
        && a.flags == b.flags
        && a.keyword_flags == b.keyword_flags
        && a.tags == b.tags
}

/// Merges a buff's modifier list into `table` under `key`, keeping the highest numeric value for
/// matching modifiers (`mergeBuff`).
pub(super) fn merge_mods(table: &mut BTreeMap<String, Vec<Mod>>, key: String, mods: Vec<Mod>) {
    let dest = table.entry(key).or_default();
    for m in mods {
        if m.mod_type != ModType::List
            && let Some(existing) = dest.iter_mut().find(|d| same_mod_params(d, &m))
        {
            if let (ModValue::Number(old_v), ModValue::Number(new_v)) = (&existing.value, &m.value)
                && new_v > old_v
            {
                *existing = m;
            }
            continue;
        }
        dest.push(m);
    }
}
