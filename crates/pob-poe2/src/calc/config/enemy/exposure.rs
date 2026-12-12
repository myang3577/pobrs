//! Exposure on the enemy (`CalcPerform.lua:3457-3510`).

use std::collections::BTreeMap;

use pob_core::mod_db::{EvalConfig, Mod, ModDB, ModStore, ModType, ModValue};

use crate::calc::setup::Env;

/// The magnitude of the strongest exposure of the element `stat`, and its source.
fn strongest_exposure(env: &Env, stat: &str, cfg: &EvalConfig) -> (f64, String) {
    let exp_mult = env.enemy_db.more(&["ExposureEffectOnSelf"], cfg);
    let extra = env.db.sum(
        ModType::Base,
        &["ExtraExposure", &format!("Extra{stat}")],
        cfg,
    );
    let inc = env.db.sum(ModType::Inc, &[&format!("{stat}Effect")], cfg);
    let mut strongest = (0.0_f64, String::new());
    for entry in env.enemy_db.tabulate(Some(ModType::Base), &[stat], cfg) {
        let ModValue::Number(val) = entry.value else {
            continue;
        };
        let own = entry.source_mod.source.as_ref();
        let skill_inc = own
            .and_then(|source| {
                env.skill_exposure_effect
                    .get(&(source.clone(), stat.to_owned()))
            })
            .copied()
            .unwrap_or(0.0);
        let scaled = ((val + extra) * (1.0 + (inc + skill_inc) / 100.0) * exp_mult).floor();
        if scaled > strongest.0 {
            strongest = (scaled, own.cloned().unwrap_or_default());
        }
    }
    strongest
}

pub(super) fn apply_exposure_debuffs(env: &mut Env, cfg: &EvalConfig) {
    let exposure_min = match env.db.override_val(&["ExposureMin"], cfg) {
        Some(ModValue::Number(n)) => Some(n),
        _ => None,
    };
    for element in ["Fire", "Cold", "Lightning"] {
        let stat = format!("{element}Exposure");
        // The resistance modifier has the source of the strongest exposure.
        let (mut mag, source) = strongest_exposure(env, &stat, cfg);
        if mag > 0.0 {
            if let Some(min_exp) = exposure_min {
                mag = mag.max(min_exp);
            }
            let condition = |name: &str| Mod::flag(&format!("Condition:{name}")).with_source("");
            env.enemy_db.add_mod(condition(&format!("Has{stat}")));
            env.enemy_db.add_mod(condition("HasExposure"));
            env.enemy_db.add_mod(
                Mod::number(&format!("{element}Resist"), ModType::Base, -mag).with_source(&source),
            );
            env.db.add_mod(condition("AppliedExposureRecently"));
        }
    }
}

/// Sets the conditions for the exposure of the config options: the player or a skill can apply it
/// (`CalcPerform.lua:540-552`).
pub(super) fn add_exposure_conditions(env: &mut Env) {
    let cfg = EvalConfig::default();
    for element in ["Fire", "Cold", "Lightning"] {
        let stat = format!("{element}Exposure");
        let chance = format!("{stat}Chance");
        let skill = ("Config".to_owned(), stat.clone());
        if env.db.sum(ModType::Base, &[&chance], &cfg) > 0.0
            || env.db.has_mod(ModType::Flag, &["InflictExposure"], &cfg)
            || env.skill_exposure_effect.contains_key(&skill)
        {
            env.db
                .add_mod(Mod::flag(&format!("Condition:CanApply{stat}")).with_source("Exposure"));
        }
    }
}

/// Sums the increased `<stat>Effect` modifiers of a skill's own modifiers.
fn exposure_effect_inc(skill_mods: &[Mod], stat: &str) -> f64 {
    let effect_name = format!("{stat}Effect");
    skill_mods
        .iter()
        .filter(|m| m.name == effect_name && m.mod_type == ModType::Inc)
        .filter_map(|m| m.value.as_number())
        .sum()
}

/// Records the exposure effect of skills that can apply exposure, for the generic exposure of the
/// `Config` source (`CalcPerform.lua:3460`).
pub(in crate::calc) fn record_config_exposure_effect(
    skill_mods: &[Mod],
    skill_db: &ModDB,
    cfg: &EvalConfig,
    out: &mut BTreeMap<(String, String), f64>,
) {
    for element in ["Fire", "Cold", "Lightning"] {
        let stat = format!("{element}Exposure");
        let chance = format!("{stat}Chance");
        if !skill_db.has_mod(ModType::Base, &[&chance], cfg)
            && !skill_db.has_mod(ModType::Flag, &["InflictExposure"], cfg)
        {
            continue;
        }
        let inc = exposure_effect_inc(skill_mods, &stat);
        let entry = out.entry(("Config".to_owned(), stat)).or_insert(inc);
        *entry = entry.max(inc);
    }
}

/// Records the increased `<Element>ExposureEffect` of the skill that creates an exposure mod.
pub(in crate::calc) fn record_exposure_effect(
    skill_mods: &[Mod],
    exposure: &Mod,
    out: &mut BTreeMap<(String, String), f64>,
) {
    let (Some(source), true) = (
        exposure.source.as_ref(),
        matches!(
            exposure.name.as_str(),
            "FireExposure" | "ColdExposure" | "LightningExposure"
        ),
    ) else {
        return;
    };
    let inc = exposure_effect_inc(skill_mods, &exposure.name);
    let entry = out
        .entry((source.clone(), exposure.name.clone()))
        .or_insert(inc);
    *entry = entry.max(inc);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exposure_effect_keeps_the_largest_skill_increase_per_source() {
        let exposure = Mod::number("ColdExposure", ModType::Base, 20.0).with_source("Skill:A");
        let mods = [
            Mod::number("ColdExposureEffect", ModType::Inc, 20.0),
            Mod::number("FireExposureEffect", ModType::Inc, 99.0),
        ];
        let mut out = BTreeMap::new();
        record_exposure_effect(&mods, &exposure, &mut out);
        record_exposure_effect(&[], &exposure, &mut out);
        let key = ("Skill:A".to_owned(), "ColdExposure".to_owned());
        assert_eq!(out.get(&key), Some(&20.0));
    }
}
