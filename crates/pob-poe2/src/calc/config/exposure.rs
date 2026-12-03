//! Exposure on the enemy (`CalcPerform.lua:3457-3510`).

use pob_core::mod_db::{EvalConfig, Mod, ModStore, ModType, ModValue};

use crate::calc::setup::Env;

pub(super) fn apply_exposure_debuffs(env: &mut Env, cfg: &EvalConfig) {
    let exp_mult = env.enemy_db.more(&["ExposureEffectOnSelf"], cfg);
    let exposure_min = match env.db.override_val(&["ExposureMin"], cfg) {
        Some(ModValue::Number(n)) => Some(n),
        _ => None,
    };
    for element in ["Fire", "Cold", "Lightning"] {
        let stat = format!("{element}Exposure");
        let extra = env.db.sum(
            ModType::Base,
            &["ExtraExposure", &format!("Extra{stat}")],
            cfg,
        );
        let inc = env.db.sum(ModType::Inc, &[&format!("{stat}Effect")], cfg);
        let mut mag = 0.0_f64;
        for entry in env.enemy_db.tabulate(Some(ModType::Base), &[&stat], cfg) {
            if let ModValue::Number(val) = entry.value {
                let skill_inc = entry
                    .source_mod
                    .source
                    .as_ref()
                    .and_then(|source| {
                        env.skill_exposure_effect
                            .get(&(source.clone(), stat.clone()))
                    })
                    .copied()
                    .unwrap_or(0.0);
                let scaled = ((val + extra) * (1.0 + (inc + skill_inc) / 100.0) * exp_mult).floor();
                mag = mag.max(scaled);
            }
        }
        if mag > 0.0 {
            if let Some(min_exp) = exposure_min {
                mag = mag.max(min_exp);
            }
            env.enemy_db
                .state
                .set_condition(&format!("Has{stat}"), true);
            env.enemy_db.state.set_condition("HasExposure", true);
            env.db.state.set_condition("AppliedExposureRecently", true);
            env.enemy_db.add_mod(
                Mod::number(&format!("{element}Resist"), ModType::Base, -mag)
                    .with_source("Exposure"),
            );
        }
    }
}
