//! Items that a minion uses, and its weapons (`CalcActiveSkill.lua:777-822`,
//! `addMinionItems` in `CalcPerform.lua:1169-1190`, and `CalcPerform.lua:1240-1263`).

use pob_core::mod_db::{EvalConfig, Mod, ModStore, ModType};
use pob_data_gen::game_data::MinionItemSource;

use super::super::{MainSkill, weapons};
use super::base;
use super::kind::MinionKind;
use crate::calc::buffs::gems::guardian::{active_item_set, item_name, item_set, set_items};
use crate::calc::gear::SlotItem;
use crate::calc::modlib::{scale_mod_with, skill_data_flag};
use crate::calc::setup::{Env, NECROMANTIC_AEGIS, is_for_sockets};
use crate::calc::weapon::WeaponData;

/// Minion type that uses The Iron Mass.
const IRON_MASS_MINION: &str = "RaisedSkeleton";
const IRON_MASS: &str = "The Iron Mass, Gladius";

/// Equipment of a minion.
pub(super) struct MinionItems {
    pub(super) weapon: WeaponData,
    /// Items that the minion wears.
    pub(super) gear: Vec<SlotItem>,
    /// Modifiers of the items.
    pub(super) mods: Vec<Mod>,
}

impl MinionItems {
    /// The equipment of the minion `kind` at `level` that `summon` summons. `summon_db` and `cfg`
    /// belong to `summon`.
    pub(super) fn new(
        env: &Env<'_>,
        summon: &MainSkill<'_>,
        (summon_db, cfg): (&dyn ModStore, &EvalConfig),
        kind: &MinionKind<'_>,
        level: u32,
    ) -> Self {
        let mut items = Self {
            weapon: base::own_weapon(kind, level, env),
            gear: Vec::new(),
            mods: Vec::new(),
        };
        let has = |key: &str| skill_data_flag(summon_db, cfg, key);
        if has("minionUseBowAndQuiver") {
            items.use_bow_and_quiver(env);
        }
        if env.keystones.iter().any(|name| name == NECROMANTIC_AEGIS) {
            items.use_shield(env);
        }
        let iron_mass = kind.id == IRON_MASS_MINION && wields(env, IRON_MASS);
        if has("minionUseMainHandWeapon") || iron_mass {
            items.use_main_hand(env);
            items.mods.extend(player_item_mods(env, "Weapon 1"));
        }
        items.use_slots(env, summon);
        items.use_parent_attack_time(env, (summon_db, cfg), kind);
        items
    }

    /// Attacks with the main hand weapon of the player.
    fn use_main_hand(&mut self, env: &Env<'_>) {
        if let Some(weapon) = weapons::main_hand(env) {
            self.weapon = weapon;
        }
    }

    /// Gets the bonuses of the shield of the player (Necromantic Aegis).
    fn use_shield(&mut self, env: &Env<'_>) {
        let set = active_item_set(env.doc).into_iter();
        for (mut item, mods) in set.flat_map(|set| set_items(env, set, ["Weapon 2"])) {
            if item.item_type == "Shield" {
                // The shield does not change the conditions of the hands of the minion.
                "Weapon 3".clone_into(&mut item.slot);
                self.gear.push(item);
                self.mods
                    .extend(mods.into_iter().filter(|m| !is_for_sockets(m)));
            }
        }
        let replace = env
            .db
            .override_val(&["ReplaceShieldBlock"], &EvalConfig::default());
        if let Some(block) = replace.and_then(|value| value.as_number()) {
            self.mods
                .push(Mod::number("ReplaceShieldBlock", ModType::Override, block));
        }
    }

    fn use_bow_and_quiver(&mut self, env: &Env<'_>) {
        if weapons::main_hand(env).is_some_and(|weapon| weapon.item_type == "Bow") {
            self.use_main_hand(env);
            self.mods.extend(player_item_mods(env, "Weapon 1"));
        }
        let global = EvalConfig::default();
        if env
            .item("Weapon 2")
            .is_some_and(|item| item.item_type == "Quiver")
        {
            let effect = env
                .db
                .sum(ModType::Base, &["WidowHailMultiplier"], &global)
                .max(1.0);
            for mut m in player_item_mods(env, "Weapon 2") {
                scale_mod_with(&mut m, effect, &env.db.state);
                self.mods.push(m);
            }
        }
        if env.db.flag(&["BlinkAndMirrorUseGloves"], &global) {
            self.mods.extend(player_item_mods(env, "Gloves"));
        }
    }

    /// Uses the items in the slots that the summoning skill names (`minionUses`).
    fn use_slots(&mut self, env: &Env<'_>, summon: &MainSkill<'_>) {
        let skill = summon.skill;
        let slots = || skill.minion_uses.iter().map(String::as_str);
        let set = if skill.minion_item_source == MinionItemSource::ItemSet {
            let id = summon.gem.and_then(|gem| gem.skill_minion_item_set);
            item_set(env.doc, id)
        } else {
            if slots().any(|slot| slot == "Weapon 1") {
                self.use_main_hand(env);
            }
            active_item_set(env.doc)
        };
        let Some(set) = set else {
            return;
        };
        for (item, mods) in set_items(env, set, slots()) {
            if item.slot == "Weapon 1"
                && let Some(weapon) = &item.weapon
            {
                self.weapon = weapon.clone();
            }
            self.gear.push(item);
            self.mods.extend(mods);
        }
    }

    /// Minions that are not specters can have the attack time of the main hand of the player.
    fn use_parent_attack_time(
        &mut self,
        env: &Env<'_>,
        (summon_db, cfg): (&dyn ModStore, &EvalConfig),
        kind: &MinionKind<'_>,
    ) {
        let flag = ["NonSpectreMinionsUseParentMainHandAttackTime"];
        // Upstream copies it when it creates the skill, before Manifested Dancing Dervishes
        // disable the weapons (`CalcActiveSkill.lua:825`).
        let parent = weapons::wielded_main_hand(env);
        if !kind.is_specter
            && summon_db.flag(&flag, cfg)
            && let Some(parent) = parent.filter(|weapon| weapon.attack_rate > 0.0)
        {
            self.weapon.attack_rate = parent.attack_rate;
        }
    }
}

/// Modifiers of the item of the player in `slot`.
fn player_item_mods(env: &Env<'_>, slot: &str) -> Vec<Mod> {
    active_item_set(env.doc)
        .into_iter()
        .flat_map(|set| set_items(env, set, [slot]))
        .flat_map(|(_, mods)| mods)
        .collect()
}

/// Whether the player wields the main hand weapon `name`.
fn wields(env: &Env<'_>, name: &str) -> bool {
    active_item_set(env.doc)
        .and_then(|set| item_name(env, set, "Weapon 1"))
        .is_some_and(|worn| worn == name)
}
