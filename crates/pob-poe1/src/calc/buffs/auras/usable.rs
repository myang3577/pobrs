//! Skills that the character cannot use.

use std::collections::BTreeSet;

use pob_core::mod_db::{EvalConfig, ModStore};

use crate::calc::setup::Env;

/// True when `DisableSkill` disables the skill (`CalcActiveSkill.lua:540-544`). Curses that an
/// item grants stay enabled under `ForceEnableCurseApplication`.
pub(in crate::calc) fn skill_disabled(
    db: &dyn ModStore,
    cfg: &EvalConfig,
    from_item: bool,
    types: &BTreeSet<String>,
) -> bool {
    let curse_application = from_item
        && types.contains("AppliesCurse")
        && db.flag(&["ForceEnableCurseApplication"], &EvalConfig::default());
    db.flag(&["DisableSkill"], cfg) && !(db.flag(&["EnableSkill"], cfg) || curse_application)
}

/// True when a skill of these types needs a shield or a staff and the character has none.
pub(in crate::calc) fn lacks_required_item(env: &Env<'_>, types: &BTreeSet<String>) -> bool {
    [
        ("RequiresShield", "Weapon 2", "Shield"),
        ("RequiresStaff", "Weapon 1", "Staff"),
    ]
    .iter()
    .any(|(name, slot, kind)| {
        types.contains(*name) && env.item(slot).is_none_or(|item| item.item_type != *kind)
    })
}
