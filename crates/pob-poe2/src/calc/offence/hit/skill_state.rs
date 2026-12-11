//! Skill flags of a calculated skill (upstream `skillFlags`). The display lists of the sidebar
//! and the Calcs tab read them.

use pob_core::SkillState;
use pob_core::mod_db::ModStore;

use super::super::hands::{HandResult, PassContext};
use crate::calc::output::CalcOutput;

/// Outputs that set a skill flag when they are above zero (`CalcOffence.lua`).
const OUTPUT_FLAGS: &[(&str, &str)] = &[
    ("LifeLeechRateTotal", "leechLife"),
    ("LifeLeechAmountPerHit", "leechLife"),
    ("EnergyShieldLeechRateTotal", "leechES"),
    ("EnergyShieldLeechAmountPerHit", "leechES"),
    ("ManaLeechRateTotal", "leechMana"),
    ("ManaLeechAmountPerHit", "leechMana"),
    ("BleedDPS", "bleed"),
    ("PoisonDPS", "poison"),
    ("IgniteDPS", "ignite"),
    ("ImpaleChance", "impale"),
    ("DecayDPS", "decay"),
    ("TotalDotInstance", "dot"),
    ("ChillEffectMod", "chill"),
    ("ShockEffectMod", "shock"),
    ("ScorchEffectMod", "scorch"),
    ("BrittleEffectMod", "brittle"),
    ("SapEffectMod", "sap"),
];

/// Skill data that the display lists read.
const DISPLAY_DATA: &[&str] = &["BleedToFire", "IgniteToChaos"];

/// State of a skill that cannot be used.
pub(super) fn disabled() -> SkillState {
    let mut state = SkillState::default();
    state.set_flag("disable", true);
    state
}

/// State of a skill after the calculation of `out`.
pub(super) fn skill_state(
    ctx: &PassContext<'_>,
    passes: &[HandResult],
    (is_attack, shield_attack, show_average): (bool, bool, bool),
    out: &CalcOutput,
) -> SkillState {
    let cfg = &passes[0].cfg;
    let data_set = |name: &str| ctx.setup.data.get(name).is_some_and(|v| *v != 0.0);
    let mut state = SkillState {
        flags: cfg.base_flags.clone(),
        ..SkillState::default()
    };
    if is_attack {
        let dual_wield = passes.len() > 1;
        state.set_flag("weapon1Attack", !shield_attack);
        state.set_flag("weapon2Attack", shield_attack || dual_wield);
        state.set_flag("bothWeaponAttack", dual_wield);
    }
    state.set_flag("showAverage", show_average);
    state.set_flag("notAverage", !show_average);
    for (data, flag) in [
        ("triggered", "triggered"),
        ("chanceToTriggerOnFocus", "focused"),
    ] {
        if data_set(data) {
            state.set_flag(flag, true);
        }
    }
    if ctx.db.flag(&["TriggeredBySnipe"], cfg) {
        state.set_flag("channelRelease", true);
    }
    if state.has_flag("projectile") && !state.has_flag("melee") {
        state.set_flag("chaining", true);
    }
    for (name, flag) in OUTPUT_FLAGS {
        if out.number(name).is_some_and(|value| value > 0.0) {
            state.set_flag(flag, true);
        }
    }
    for mode in ["buffs", "combat", "effective"] {
        state.set_flag(mode, true);
    }
    for name in DISPLAY_DATA {
        if data_set(name) {
            state.data.insert((*name).to_owned());
        }
    }
    state
}
