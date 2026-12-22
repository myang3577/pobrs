//! Curses that modifiers apply without a skill (`ExtraCurse`, `CalcPerform.lua:3247-3295`).

use std::collections::BTreeMap;

use pob_core::mod_db::{EvalConfig, Mod, ModStore, ModType, ModValue, StoreState};

use super::{CURSE_PRIORITY, Curse, CursePass, table_value};
use crate::calc::buffs::gems::level_stats;
use crate::calc::buffs::stat_map::stat_map_entries;
use crate::calc::buffs::supports::granted_effect;
use crate::calc::modlib::scale_mod_with;
use crate::calc::setup::Env;
use crate::calc::setup::granted_skills::entry_skill;

/// A curse of an `ExtraCurse` modifier.
struct ExtraCurse {
    skill_id: String,
    name: String,
    on_player: bool,
    mods: Vec<Mod>,
    /// Increased and more effect against players.
    against_player: (f64, f64),
}

fn read_curse(env: &Env<'_>, entry: &BTreeMap<String, ModValue>) -> Option<ExtraCurse> {
    let skill = entry_skill(env.data, entry)?;
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "Skill levels are small and positive."
    )]
    let level = entry.get("level")?.as_number()?.clamp(1.0, 100.0) as u32;
    let gem = granted_effect(skill, level);
    let source = format!("Skill:{}", skill.name);
    let entries = stat_map_entries(
        skill,
        &level_stats(&gem, env.constants),
        env.constants,
        &source,
    );
    let effect = |kind: ModType| {
        entries
            .iter()
            .filter(move |(m, _)| m.name == "CurseEffectAgainstPlayer" && m.mod_type == kind)
            .filter_map(|(m, _)| m.value.as_number())
    };
    let against_player = (
        effect(ModType::Inc).sum(),
        effect(ModType::More)
            .map(|value| 1.0 + value / 100.0)
            .product(),
    );
    let mods = entries
        .iter()
        .filter(|(_, global)| {
            global
                .as_ref()
                .is_some_and(|global| global.effect_type == "Curse")
        })
        .map(|(m, _)| m.clone())
        .collect();
    Some(ExtraCurse {
        skill_id: skill.id.clone(),
        name: skill.name.clone(),
        on_player: entry.get("applyToPlayer") == Some(&ModValue::Bool(true)),
        mods,
        against_player,
    })
}

/// Queues the extra curses on the enemy, and applies those on the player. A curse on the player
/// takes no slot.
pub(in crate::calc::buffs) fn collect(env: &mut Env<'_>, pass: &mut CursePass) {
    let cfg = EvalConfig::default();
    super::super::named::consecrated_ground_curse_effect(env);
    let curses: Vec<ExtraCurse> = env
        .db
        .list(&["ExtraCurse"], &cfg)
        .iter()
        .filter_map(|value| match value {
            ModValue::ListEntry(entry) => read_curse(env, entry),
            _ => None,
        })
        .collect();
    for curse in curses {
        if curse.on_player {
            curse_player(env, curse);
        } else if !env.enemy_db.flag(&["Hexproof"], &cfg)
            || env.db.flag(&["CursesIgnoreHexproof"], &cfg)
        {
            let inc = env.enemy_db.sum(ModType::Inc, &["CurseEffectOnSelf"], &cfg);
            let scale = (1.0 + inc / 100.0) * env.enemy_db.more(&["CurseEffectOnSelf"], &cfg);
            pass.curses.push(Curse {
                priority: table_value(&CURSE_PRIORITY, &curse.skill_id),
                mods: scaled(curse.mods, scale, &env.db.state),
                name: curse.name,
                is_mark: false,
                ignore_hex_limit: false,
                socketed_limit: false,
            });
        }
    }
}

fn curse_player(env: &mut Env<'_>, curse: ExtraCurse) {
    if env
        .db
        .sum(ModType::Base, &["AvoidCurse"], &EvalConfig::default())
        >= 100.0
    {
        return;
    }
    let count = env.db.state.multipliers.get("CurseOnSelf").copied();
    let state = &mut env.db.state;
    state.set_condition("Cursed", true);
    state.set_condition(&format!("AffectedBy{}", curse.name.replace(' ', "")), true);
    state.set_multiplier("CurseOnSelf", count.unwrap_or(0.0) + 1.0);
    let cfg = EvalConfig {
        skill_name: Some(curse.name),
        ..EvalConfig::default()
    };
    let (inc, more) = curse.against_player;
    let inc = inc + env.db.sum(ModType::Inc, &["CurseEffectOnSelf"], &cfg);
    let more = more * env.db.more(&["CurseEffectOnSelf"], &cfg);
    let scale = ((1.0 + inc / 100.0) * more).max(0.0);
    for m in scaled(curse.mods, scale, &env.db.state) {
        env.db.add_mod(m);
    }
}

fn scaled(mut mods: Vec<Mod>, scale: f64, state: &StoreState<'_>) -> Vec<Mod> {
    for m in &mut mods {
        scale_mod_with(m, scale, state);
    }
    mods
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_effect_of_a_curse_keeps_the_places_of_precise_modifiers() {
        let mut state = StoreState::default();
        state.set_high_precision_mod("SelfCritChance", ModType::Base, 2);
        let mods = vec![Mod::number("SelfCritChance", ModType::Base, 1.5)];
        let mods = scaled(mods, 1.5, &state);
        assert_eq!(mods[0].value, ModValue::Number(2.25));
    }
}
