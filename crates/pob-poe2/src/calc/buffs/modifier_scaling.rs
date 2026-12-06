//! Scaling and merging of the modifiers that buffs grant.

use pob_core::mod_db::{Mod, ModDB, ModStore, ModTag, ModType, ModValue};

use crate::calc::setup::Env;

pub(in crate::calc) fn scale_one(env: &Env, modifier: Mod, mult: f64) -> Mod {
    scale_in(&env.db, modifier, mult)
}

/// Scales one modifier using the precision rules of `parent`.
pub(in crate::calc) fn scale_in(parent: &ModDB<'_>, mut modifier: Mod, mult: f64) -> Mod {
    if (mult - 1.0).abs() < 1e-12 {
        return modifier;
    }
    if modifier.name == "MinionModifier" && modifier.mod_type == ModType::List {
        if !modifier.tags.contains(&ModTag::Unscalable) {
            scale_minion_mod(parent, &mut modifier.value, mult);
        }
        return modifier;
    }
    scale_numeric(parent, modifier, mult)
}

fn scale_minion_mod(parent: &ModDB<'_>, entry: &mut ModValue, mult: f64) {
    if let ModValue::ListEntry(fields) = entry
        && let Some(ModValue::Text(json)) = fields.get_mut("mod")
        && let Ok(mut inner) = serde_json::from_str::<Mod>(json)
    {
        // ScaleAddMod checks Unscalable on the outer modifier and rounds by the inner stat.
        let tags = std::mem::take(&mut inner.tags);
        let mut scaled = scale_numeric(parent, inner, mult);
        scaled.tags = tags;
        if let Ok(value) = serde_json::to_string(&scaled) {
            *json = value;
        }
    }
}

fn scale_numeric(parent: &ModDB<'_>, modifier: Mod, mult: f64) -> Mod {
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
