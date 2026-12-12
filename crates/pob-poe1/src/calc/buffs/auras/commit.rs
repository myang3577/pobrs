//! Puts the buffs of a [`BuffPass`] on the player, the minions, and the enemy.

use std::collections::BTreeMap;

use pob_core::mod_db::{Mod, ModStore};

use super::{BuffPass, party};
use crate::calc::buffs::{
    ailment_sources, curses, flasks, merge_mods, normalize_impale_stacks, select_guard_skills,
};
use crate::calc::output::Poe1CalcOutput;
use crate::calc::setup::Env;

/// Applies the buffs of the pass, and keeps the extra auras of the party members in `env`.
pub(super) fn commit_buff_pass(env: &mut Env<'_>, mut pass: BuffPass, out: &mut Poe1CalcOutput) {
    apply_guards(&mut pass);
    pass.apply_party(env);
    let party = std::mem::take(&mut pass.party);
    pass.curses
        .add_party_curses(env, &party.curses, party.curse_limit);
    for cond in pass.conditions {
        env.db.state.set_condition(&cond, true);
    }
    if pass.active_mine_count > 0.0 {
        let prev = env
            .enemy_db
            .state
            .multipliers
            .get("ActiveMineCount")
            .copied()
            .unwrap_or(0.0);
        env.enemy_db
            .state
            .set_multiplier("ActiveMineCount", prev.max(pass.active_mine_count));
    }
    if let Some(limit) = pass.skill_meta.hex_doom_limit {
        out.set("HexDoomLimit", limit);
    }
    if pass.skill_meta.has_bonechill {
        out.set_flag("HasBonechill", true);
    }
    if env.mode.buffs() && !pass.auras_self.is_empty() {
        let count = f64::from(u32::try_from(pass.auras_self.len()).unwrap_or(u32::MAX));
        env.db.state.set_multiplier("AuraAffectingSelf", count);
    }
    pass.global_db.into_iter().for_each(|m| env.db.add_mod(m));
    pass.ailment_sources.commit(env);
    // Upstream calculates the flask recovery again before the curses on the player and the
    // buffs (`CalcPerform.lua:3216`).
    flasks::apply_recovery(&mut env.db, &env.flask_recoveries);
    curses::extra::collect(env, &mut pass.curses);
    curses::apply(env, pass.curses, out);
    let totem_auras = pass.totem_auras.apply(&mut env.db);
    pass.minion_buffs.commit(env);
    env.party_exports = pass.exports.take();
    // Each merged self buff counts once, except buffs of `thisIsNotABuff` skills
    // (`CalcPerform.lua:3445`).
    let buff_count = pass
        .merged
        .keys()
        .filter(|k| !pass.not_buff.contains(*k))
        .count();
    if buff_count > 0 {
        let prev = env
            .db
            .state
            .multipliers
            .get("BuffOnSelf")
            .copied()
            .unwrap_or(0.0);
        let added = f64::from(u32::try_from(buff_count).unwrap_or(u32::MAX));
        env.db.state.set_multiplier("BuffOnSelf", prev + added);
    }
    env.effects.buffs = buffs(&pass.merged, totem_auras);
    pass.merged
        .into_values()
        .flatten()
        .for_each(|m| env.db.add_mod(m));
    // A debuff can depend on the buffs of its skill.
    pass.debuffs.apply(env);
    party::apply_party_debuffs(env, &party.aura_debuffs);
    party::apply_party_debuffs(env, &party.vaal_aura_debuffs);
    ailment_sources::wither_player(env);
    // After the buffs, so that chilling areas benefit from them (`CalcPerform.lua:3477`).
    for m in pass.ailment_sources.chill_overrides(&env.db) {
        env.db.add_mod(m);
    }
    normalize_impale_stacks(env);
    env.party_extra_auras = party.extra_auras;
}

/// The buffs on the player with their modifiers: the merged buffs without their type, and the
/// auras of the totems (`env.buffs`).
fn buffs(
    merged: &BTreeMap<String, Vec<Mod>>,
    totems: BTreeMap<String, Vec<Mod>>,
) -> BTreeMap<String, Vec<Mod>> {
    let mut buffs: BTreeMap<String, Vec<Mod>> = BTreeMap::new();
    for (key, mods) in merged {
        let name = key.split_once(':').map_or(key.as_str(), |(_, name)| name);
        buffs
            .entry(name.to_owned())
            .or_default()
            .extend(mods.iter().cloned());
    }
    let totems = totems
        .into_iter()
        .map(|(name, mods)| (format!("Totem {name}"), mods));
    buffs.extend(totems);
    buffs
}

/// Applies active Guard skills (`Vaal Molten Shell` alone, else Vaal guards + one non-Vaal guard).
fn apply_guards(pass: &mut BuffPass) {
    let (selected, non_vaal) = select_guard_skills(&pass.guard_order);
    if non_vaal {
        pass.conditions
            .push("AffectedByNonVaalGuardSkill".to_owned());
    }
    for name in selected {
        pass.record_affected_by("Guard", &name);
        pass.conditions.push("AffectedByGuardSkill".to_owned());
        if let Some(mods) = pass.guards.remove(&name) {
            merge_mods(&mut pass.merged, format!("Guard:{name}"), mods);
        }
    }
}
