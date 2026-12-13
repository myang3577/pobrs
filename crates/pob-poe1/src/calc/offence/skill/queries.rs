//! Read-only queries against the resolved main skill for defence, buff, and condition stages.

use pob_core::mod_db::{EvalConfig, ModStore, ModType};

use super::super::skill_misc;
use super::MainSkill;
use crate::calc::setup::Env;

/// Returns true when the support gem with `support_id` supports the main skill
/// (`skillModList:Flag(nil, "SupportedBy...")`).
pub(in crate::calc) fn main_skill_supported_by(env: &Env<'_>, support_id: &str) -> bool {
    MainSkill::resolve(env).is_some_and(|main| main.is_supported_by(support_id))
}

/// Whether the selected skill is used by a totem.
pub(in crate::calc) fn main_skill_is_totem(env: &Env<'_>) -> bool {
    MainSkill::resolve(env).is_some_and(|main| main.has_flag("totem"))
}

/// Whether the player itself uses the selected skill.
pub(in crate::calc) fn main_skill_is_self_cast(env: &Env<'_>) -> bool {
    MainSkill::resolve(env)
        .is_some_and(|main| !main.is_ground_skill() && !main.has_type("Triggered"))
}

/// The query of the selected skill.
pub(in crate::calc) fn main_skill_config(env: &Env<'_>) -> EvalConfig {
    MainSkill::resolve(env).map_or_default(|main| main.config())
}

/// Conditions that the main skill implies in combat, such as `AttackedRecently`.
pub(in crate::calc) fn main_skill_conditions(env: &Env<'_>) -> Vec<&'static str> {
    MainSkill::resolve(env).map_or_default(|skill| skill_misc::recent_conditions(&skill))
}

/// `FortifyDuration` increase and override from the main skill's modifier store
/// (`CalcPerform.lua:681, 687`), falling back to `env.db` when there is no main skill.
pub(in crate::calc) fn main_skill_fortify_duration(env: &Env<'_>) -> (f64, Option<f64>) {
    let cfg = EvalConfig::default();
    let read = |store: &dyn ModStore| {
        let inc = store.sum(ModType::Inc, &["FortifyDuration"], &cfg);
        let over = store
            .override_val(&["FortifyDuration"], &cfg)
            .and_then(|v| v.as_number());
        (inc, over)
    };
    MainSkill::resolve(env).map_or_else(|| read(&env.db), |main| read(&main.mod_db(env)))
}
