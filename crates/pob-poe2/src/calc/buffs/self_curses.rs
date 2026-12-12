//! Extra curses that modifiers apply to the player (`CalcPerform.lua`).

use pob_core::mod_db::{EvalConfig, ModDB, ModStore, ModType, ModValue};
use pob_data_gen::constants::Poe2Constants;
use pob_data_gen::game_data::{GameDataBundle, SkillDef};

use crate::calc::config::curses::scale_curse_mod;
use crate::calc::setup::Env;
use crate::calc::skill::{self, BuildOptions};

pub(in crate::calc) fn apply_self_curses(
    env: &mut Env,
    data: &GameDataBundle,
    constants: &Poe2Constants,
) {
    let curses: Vec<_> = env
        .db
        .list(&["ExtraCurse"], &EvalConfig::default())
        .iter()
        .filter_map(|value| {
            let ModValue::ListEntry(fields) = value else {
                return None;
            };
            if fields.get("applyToPlayer") != Some(&ModValue::Bool(true)) {
                return None;
            }
            let ModValue::Text(name) = fields.get("skillName")? else {
                return None;
            };
            let level = fields.get("level")?.as_number()?;
            let skill = data
                .gems
                .iter()
                .filter(|gem| gem.name.eq_ignore_ascii_case(name))
                .filter_map(|gem| data.skill_for_gem(gem))
                .find(|skill| skill.skill_types.iter().any(|kind| kind == "AppliesCurse"))?;
            Some((skill, level))
        })
        .collect();
    for (skill, level) in curses {
        apply_curse(env, data, constants, skill, level);
    }
}

fn apply_curse(
    env: &mut Env,
    data: &GameDataBundle,
    constants: &Poe2Constants,
    curse: &SkillDef,
    level: f64,
) {
    let cfg = EvalConfig::default();
    if env.db.sum(ModType::Base, &["AvoidCurse"], &cfg) >= 100.0 {
        return;
    }
    let setup = skill::build_skill(
        curse,
        None,
        &[],
        data,
        constants,
        level - 1.0,
        BuildOptions {
            collect_globals: true,
            include_alt_quality: false,
            minion: None,
            granted_by_support: false,
            level_db: &env.db,
        },
    );
    let mut curse_db = ModDB::new();
    curse_db.add_list(&setup.mods);

    let state = &mut env.db.state;
    let count = state.multipliers.get("CurseOnSelf").copied().unwrap_or(0.0);
    state.set_condition("Cursed", true);
    state.set_condition(&format!("AffectedBy{}", curse.name.replace(' ', "")), true);
    state.set_multiplier("CurseOnSelf", count + 1.0);

    let curse_cfg = EvalConfig {
        skill_name: Some(curse.name.clone()),
        ..EvalConfig::default()
    };
    let inc = env.db.sum(ModType::Inc, &["CurseEffectOnSelf"], &curse_cfg)
        + curse_db.sum(ModType::Inc, &["CurseEffectAgainstPlayer"], &cfg);
    let more = env.db.more(&["CurseEffectOnSelf"], &curse_cfg)
        * curse_db.more(&["CurseEffectAgainstPlayer"], &cfg);
    let scale = ((1.0 + inc / 100.0) * more).max(0.0);
    for global in setup.global_mods {
        if global.effect_type == "Curse" {
            env.db.add_mod(scale_curse_mod(env, global.modifier, scale));
        }
    }
}
