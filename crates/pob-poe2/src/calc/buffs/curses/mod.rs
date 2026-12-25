//! Curses and marks of the player on the enemy (`CalcPerform.lua:2555-2600` and `3095-3150`).

mod doom;

pub(super) use self::doom::Doom;

use std::collections::BTreeSet;

use pob_core::build_xml::{GemSpec, SkillGroup};
use pob_core::mod_db::{EvalConfig, Mod, ModDB, ModStore, ModType};
use pob_data_gen::game_data::GameDataBundle;

use super::{meets_effect_condition, merge_mod};
use crate::calc::config;
use crate::calc::setup::Env;
use crate::calc::skill::presence;
use crate::calc::skill::{self, GlobalMod};

/// Curse priority keyed by granted effect ID (`data.cursePriority`).
const CURSE_PRIORITY: [(&str, usize); 11] = [
    ("TemporalChainsPlayer", 1),
    ("AzmeriFabricationTemporalChains", 1),
    ("EnfeeblePlayer", 2),
    ("AzmeriFabricationEnfeeble", 2),
    ("VulnerabilityPlayer", 3),
    ("SerpentClanCurse", 3),
    ("ElementalWeaknessPlayer", 4),
    ("DespairPlayer", 8),
    ("AzmeriFabricationDespair", 8),
    ("AssassinsMarkPlayer", 11),
    ("SnipersMarkPlayer", 12),
];
/// Slots from the lowest to the highest priority. The curses of rings have the same priority.
const SLOTS: &str = "Weapon 1,Amulet,Helmet,Weapon 2,Body Armour,Gloves,Boots,Ring 1";
/// Highest socket that counts.
const MAX_SOCKET: usize = 8;

fn curse_priority(skill_id: &str) -> usize {
    CURSE_PRIORITY
        .iter()
        .find(|(id, _)| *id == skill_id)
        .map_or(0, |(_, priority)| *priority)
}

/// A curse or a mark of a skill.
#[derive(Debug)]
pub(super) struct Curse {
    name: String,
    priority: usize,
    is_mark: bool,
    /// Whether the curse does not count for the limit.
    ignores_limit: bool,
    mods: Vec<Mod>,
}

impl Curse {
    /// A curse of a minion (`determineCursePriority` of a skill without a socket group).
    pub(super) fn of_minion(skill_id: &str, name: &str, is_aura: bool, mods: Vec<Mod>) -> Self {
        let source = if is_aura { 20 } else { 0 };
        Self {
            name: name.to_owned(),
            priority: source * 1000 + 100 + curse_priority(skill_id),
            is_mark: false,
            ignores_limit: false,
            mods,
        }
    }

    /// A curse of a party member. It has the lowest priority, so it only takes a free slot.
    pub(super) fn of_party(name: &str, is_mark: bool, mods: Vec<Mod>) -> Self {
        Self {
            name: name.to_owned(),
            priority: 0,
            is_mark,
            ignores_limit: false,
            mods,
        }
    }
}

/// Position of `name` in `list`, from 1. 0 when the list does not have it.
fn rank(list: &str, name: &str) -> usize {
    let position = list.split(',').position(|entry| entry == name);
    position.map_or(0, |index| index + 1)
}

/// The skill that curses.
pub(super) struct CurseSource<'a> {
    pub skill_id: &'a str,
    pub env: &'a Env<'a>,
    pub group: &'a SkillGroup,
    pub skill_db: &'a ModDB<'a>,
    pub cfg: &'a EvalConfig,
    pub types: &'a BTreeSet<String>,
    pub data: &'a GameDataBundle,
}

impl CurseSource<'_> {
    /// Priority of the curse `name` (`determineCursePriority`). A curse from an aura is more
    /// important than one from an item. After that the slot, the socket, and the skill ID count.
    fn priority(&self, name: &str) -> usize {
        let is_gem = |gem: &GemSpec| {
            let def = skill::gem_def(self.data, gem);
            def.map_or(gem.name_spec == name, |def| {
                def.granted_effect_id == self.skill_id || def.name == name
            })
        };
        let socket = self.group.gems.iter().position(is_gem);
        let socket = socket.map_or(1, |index| (index + 1).min(MAX_SOCKET));
        let from_item = self.group.source.is_some();
        let slot = match self.group.slot.as_deref().unwrap_or_default() {
            "Ring 2" | "Ring 3" => "Ring 1",
            slot => crate::calc::items::base_weapon_slot_name(slot),
        };
        let source = match (self.types.contains("Aura"), from_item) {
            (true, _) => 20,
            (false, true) => 11,
            (false, false) => 0,
        };
        (source + rank(SLOTS, slot)) * 1000 + socket * 100 + curse_priority(self.skill_id)
    }

    /// The curses among the global modifiers of the skill.
    pub(super) fn curses(&self, globals: &[GlobalMod]) -> Vec<Curse> {
        let Self {
            env,
            skill_db,
            cfg,
            types,
            ..
        } = self;
        let is_mark = types.contains("Mark");
        let is_aura = types.contains("Aura");
        let mut curses: Vec<Curse> = Vec::new();
        // Only marks apply outside the effective mode (`CalcPerform.lua:2558`).
        if !is_mark && !env.mode.effective() {
            return curses;
        }
        if is_aura && env.db.flag(&["SelfAurasOnlyAffectYou"], cfg) {
            return curses;
        }
        let multiplier = config::curses::curse_multiplier(env, skill_db, cfg, is_mark, is_aura);
        let applies = |global: &&GlobalMod| {
            global.effect_type == "Curse" && meets_effect_condition(env, skill_db, global, cfg)
        };
        for global in globals.iter().filter(applies) {
            let scaled = config::curses::scale_curse_mod(env, global.modifier.clone(), multiplier);
            if let Some(curse) = curses.iter_mut().find(|c| c.name == global.effect_name) {
                merge_mod(&mut curse.mods, scaled);
            } else {
                curses.push(Curse {
                    name: global.effect_name.clone(),
                    priority: self.priority(&global.effect_name),
                    is_mark,
                    ignores_limit: !is_mark && skill_db.flag(&["CursesIgnoreCurseLimit"], cfg),
                    mods: vec![scaled],
                });
            }
        }
        curses
    }
}

/// Puts each curse in one of `limit` slots. A curse replaces the same curse or another curse with
/// a lower priority.
fn select(curses: Vec<Curse>, limit: usize) -> Vec<Curse> {
    let mut slots: Vec<Curse> = Vec::new();
    for curse in curses {
        let same = slots.iter().position(|slot| slot.name == curse.name);
        let is_lower = |slot: &Curse| slot.priority < curse.priority;
        let slot = if let Some(same) = same {
            is_lower(&slots[same]).then_some(same)
        } else if slots.len() < limit {
            slots.push(curse);
            continue;
        } else {
            slots.iter().rposition(is_lower)
        };
        if let Some(slot) = slot {
            slots[slot] = curse;
        }
    }
    slots
}

#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "Curse and mark limits are small."
)]
fn limits(env: &Env) -> (usize, usize) {
    let cfg = EvalConfig::default();
    let hexproof =
        env.enemy_db.flag(&["Hexproof"], &cfg) && !env.db.flag(&["CursesIgnoreHexproof"], &cfg);
    let curses = if hexproof {
        0.0
    } else if env.db.flag(&["CurseLimitIsMaximumPowerCharges"], &cfg) {
        env.db.combine(&["PowerChargesMax"], &cfg)
    } else {
        env.db.sum(ModType::Base, &["EnemyCurseLimit"], &cfg)
    };
    let marks = env.db.sum(ModType::Base, &["EnemyMarkLimit"], &cfg);
    (curses.max(0.0) as usize, marks.max(0.0) as usize)
}

/// Applies the curses that the limits allow to the enemy.
pub(super) fn commit(env: &mut Env, curses: Vec<Curse>) {
    let (curse_limit, mark_limit) = limits(env);
    let (marks, curses): (Vec<_>, Vec<_>) = curses.into_iter().partition(|curse| curse.is_mark);
    let (unlimited, limited): (Vec<_>, Vec<_>) =
        curses.into_iter().partition(|curse| curse.ignores_limit);
    let mut curses = select(limited, curse_limit);
    let count = curses.len() + unlimited.len();
    curses.extend(unlimited);
    let curses = select(curses, count);
    let marks = select(marks, mark_limit);
    let count = u32::try_from(curses.len()).map_or(f64::MAX, f64::from);
    env.db.state.set_multiplier("CurseOnEnemy", count);
    let names = curses
        .iter()
        .chain(&marks)
        .map(|curse| (curse.name.clone(), curse.mods.clone()));
    env.effects.curses = names.collect();
    if curses.is_empty() && marks.is_empty() {
        return;
    }
    if !curses.is_empty() {
        env.enemy_db.state.set_condition("Cursed", true);
    }
    if !marks.is_empty() {
        env.enemy_db.state.set_condition("Marked", true);
    }
    for mut curse in curses.into_iter().chain(marks) {
        presence::resolve_player_multipliers(env, &mut curse.mods);
        env.enemy_db.add_list(&curse.mods);
    }
}

#[cfg(test)]
mod tests {
    use super::{Curse, select};

    fn curse(name: &str, priority: usize) -> Curse {
        Curse {
            name: name.to_owned(),
            priority,
            is_mark: false,
            ignores_limit: false,
            mods: Vec::new(),
        }
    }

    #[test]
    fn a_curse_replaces_a_curse_with_a_lower_priority() {
        let names = |curses: Vec<Curse>, limit| -> Vec<String> {
            let selected = select(curses, limit);
            selected.into_iter().map(|curse| curse.name).collect()
        };
        let skill = || curse("Elemental Weakness", 104);
        let item = || curse("Enfeeble", 12_102);
        assert_eq!(names(vec![skill(), item()], 1), ["Enfeeble"]);
        assert_eq!(names(vec![item(), skill()], 1), ["Enfeeble"]);
        assert_eq!(
            names(vec![skill(), item()], 2),
            ["Elemental Weakness", "Enfeeble"]
        );
        assert_eq!(names(vec![skill(), skill()], 2), ["Elemental Weakness"]);
    }

    #[test]
    fn curse_priority_keys_by_granted_effect_id() {
        let despair = Curse::of_minion("DespairPlayer", "Temporal Chains", false, Vec::new());
        let temp_chains = Curse::of_minion("TemporalChainsPlayer", "Despair", false, Vec::new());
        assert!(despair.priority > temp_chains.priority);
        let selected = select(vec![temp_chains, despair], 1);
        assert_eq!(selected.len(), 1);
        assert_eq!(selected[0].name, "Temporal Chains");
    }
}
