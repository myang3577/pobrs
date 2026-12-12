//! The enemy modifiers that a build exports for its party members (`CalcPerform.lua:3927-3956`).

use crate::mod_db::{Mod, ModDB, ModStore, ModTag, ModValue};

/// Whether the enemy modifiers of the name export.
#[must_use]
pub fn exports_enemy_mod_name(name: &str) -> bool {
    (name.contains("Resist") && !name.contains("Totem") && !name.contains("Max"))
        || name.contains("Damage")
        || name.contains("ActionSpeed")
        || name.contains("SelfCrit")
        || (name.contains("Multiplier") && !name.contains("Max") && !name.contains("Impale"))
}

/// Whether the enemy modifiers `db` have a modifier of the name whose first value is true.
fn first_true(db: &ModDB<'_>, name: &str) -> bool {
    let mut first = None;
    db.visit_mods(name, &mut |m| {
        first.get_or_insert_with(|| m.value.clone());
    });
    first.is_some_and(|value| value.is_truthy())
}

/// Whether an enemy modifier exports: not 0, not from the config, the base of the enemy, or the
/// party, not of a curse or an aura debuff, and with its first condition or multiplier on the
/// enemy `db`.
#[must_use]
pub fn exports_enemy_mod(db: &ModDB<'_>, m: &Mod) -> bool {
    let source = m.source.as_deref().unwrap_or_default();
    if matches!(m.value, ModValue::Number(n) if n == 0.0)
        || matches!(source, "EnemyConfig" | "Base")
        || source.contains("Delirious")
        || source.starts_with("Party")
    {
        return false;
    }
    let of_curse = m.tags.iter().any(|tag| {
        matches!(tag, ModTag::GlobalEffect { effect_type, .. }
            if effect_type == "Curse" || effect_type == "AuraDebuff")
    });
    if of_curse {
        return false;
    }
    match m.tags.first() {
        Some(ModTag::Condition { var, .. }) => first_true(db, &format!("Condition:{var}")),
        Some(ModTag::ConditionList { var_list, .. }) => var_list
            .first()
            .is_some_and(|var| first_true(db, &format!("Condition:{var}"))),
        Some(ModTag::Multiplier(tag)) => first_true(db, &format!("Multiplier:{}", tag.var)),
        _ => true,
    }
}
