//! Scaling and merging of the modifiers that buffs grant.

use pob_core::mod_db::{Mod, ModDB, ModStore, ModType, ModValue};

use crate::calc::setup::Env;

pub(in crate::calc) fn scale_one(env: &Env, modifier: Mod, mult: f64) -> Mod {
    scale_in(&env.db, modifier, mult)
}

/// Scales one modifier as `scale_add_list` of a database below `parent` does.
pub(in crate::calc) fn scale_in(parent: &ModDB<'_>, modifier: Mod, mult: f64) -> Mod {
    if (mult - 1.0).abs() < 1e-12 {
        return modifier;
    }
    let name = modifier.name.clone();
    let mut temp = ModDB::with_parent(parent);
    temp.scale_add_list(&[modifier], mult);
    let mut out = None;
    temp.visit_mods(&name, &mut |m| {
        out = Some(m.clone());
    });
    out.unwrap_or_else(|| Mod::number(&name, ModType::Base, 0.0))
}

pub(in crate::calc) fn merge_mod(dest: &mut Vec<Mod>, candidate: Mod) {
    if candidate.mod_type != ModType::List
        && let Some(existing) = dest.iter_mut().find(|m| {
            m.name == candidate.name
                && m.mod_type == candidate.mod_type
                && m.flags == candidate.flags
                && m.keyword_flags == candidate.keyword_flags
                && m.tags == candidate.tags
        })
    {
        if let (ModValue::Number(cur), ModValue::Number(new)) = (&existing.value, &candidate.value)
            && *new > *cur
        {
            *existing = candidate;
        }
        return;
    }
    dest.push(candidate);
}
