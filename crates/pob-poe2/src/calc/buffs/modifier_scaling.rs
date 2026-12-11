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
    if modifier.mod_type == ModType::List {
        if !modifier.tags.contains(&ModTag::Unscalable) {
            scale_wrapped_mod(parent, &mut modifier.value, mult);
        }
        return modifier;
    }
    scale_numeric(parent, modifier, mult)
}

/// Scales the modifier inside a list entry such as `MinionModifier`.
fn scale_wrapped_mod(parent: &ModDB<'_>, entry: &mut ModValue, mult: f64) {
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

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use pob_core::mod_db::{Mod, ModDB, ModTag, ModType, ModValue};

    use super::scale_in;

    fn minion_list_mod(inner: &Mod, outer_tags: Vec<ModTag>) -> Result<Mod, String> {
        let json = serde_json::to_string(inner).map_err(|e| e.to_string())?;
        let mut m = Mod::new(
            "MinionModifier",
            ModType::List,
            ModValue::ListEntry(BTreeMap::from([("mod".to_owned(), ModValue::Text(json))])),
        );
        m.tags = outer_tags;
        Ok(m)
    }

    fn inner_mod(scaled: &Mod) -> Result<Mod, String> {
        let ModValue::ListEntry(fields) = &scaled.value else {
            return Err("expected list entry".to_owned());
        };
        let Some(ModValue::Text(json)) = fields.get("mod") else {
            return Err("expected serialized inner mod".to_owned());
        };
        serde_json::from_str(json).map_err(|e| e.to_string())
    }

    #[test]
    fn scale_minion_mod_respects_unscalable_and_inner_precision() -> Result<(), String> {
        let mut parent = ModDB::new();
        parent
            .state
            .set_high_precision_mod("CritChance", ModType::Inc, 3);

        // Outer `Unscalable` keeps the inner value untouched.
        let inner = Mod::number("Damage", ModType::Inc, 10.0);
        let outer_unscalable = minion_list_mod(&inner, vec![ModTag::Unscalable])?;
        let scaled = scale_in(&parent, outer_unscalable, 1.5);
        assert_eq!(inner_mod(&scaled)?.value, ModValue::Number(10.0));

        // Inner `Unscalable` is ignored during numeric scaling and restored on the result.
        let inner_unscalable =
            Mod::number("Damage", ModType::Inc, 10.0).with_tag(ModTag::Unscalable);
        let scaled = scale_in(
            &parent,
            minion_list_mod(&inner_unscalable, Vec::new())?,
            1.5,
        );
        let out = inner_mod(&scaled)?;
        assert_eq!(out.value, ModValue::Number(15.0));
        assert_eq!(out.tags, vec![ModTag::Unscalable]);

        // Fractional inner stat defaults to 1 decimal place (floor), while high-precision stat
        // keeps the configured decimal places from `parent`.
        let fractional = Mod::number("LifeRegenPercent", ModType::Base, 1.5);
        let scaled_frac = scale_in(&parent, minion_list_mod(&fractional, Vec::new())?, 1.25);
        assert_eq!(inner_mod(&scaled_frac)?.value, ModValue::Number(1.8));

        let high_prec = Mod::number("CritChance", ModType::Inc, 10.125);
        let scaled_hp = scale_in(&parent, minion_list_mod(&high_prec, Vec::new())?, 1.25);
        assert_eq!(inner_mod(&scaled_hp)?.value, ModValue::Number(12.656));
        Ok(())
    }
}
