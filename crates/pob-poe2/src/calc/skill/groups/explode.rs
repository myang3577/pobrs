//! The explosions of the enemies that the player kills, and their socket group, which upstream
//! adds to a build with a passive or an item that lets enemies explode (`CalcSetup.lua:2031-2075`).

use pob_core::mod_db::{ModStore, ModType};
use pob_data_gen::game_data::GameDataBundle;

use super::{GrantedGroups, level_1_gem};
use crate::calc::setup::Env;

const SOURCE: &str = "Explode";
const SKILL_ID: &str = "EnemyExplode";
const LABEL: &str = "On Kill Monster Explosion";

/// Explosion of an enemy that the player kills (`EnemyExplode`).
#[derive(Debug, Clone, Copy)]
pub(in crate::calc) struct MonsterExplosion {
    /// Chance that the enemy explodes, in percent (`ExplodeChance`).
    pub chance: f64,
    /// Life of the enemy, which sets the damage of the explosion (`monsterLife`).
    pub monster_life: f64,
}

/// The explode sources of the player: the passives that let enemies explode, the unallocated
/// nodes in the radius of a jewel that do, then the items that do, as upstream adds them
/// (`CalcSetup.lua:334-338`, `:439-446`, `:1285-1287`). Other `CanExplode` modifiers, such as
/// custom ones, are no source. The explosion gem at index `n` of the group uses the source at
/// index `n`.
pub(in crate::calc) fn explode_sources(env: &Env<'_>) -> Vec<String> {
    let (mut tree, mut items): (Vec<String>, Vec<String>) = (Vec::new(), Vec::new());
    env.db.visit_mods("CanExplode", &mut |modifier| {
        let Some(source) = modifier
            .source
            .as_ref()
            .filter(|_| modifier.mod_type == ModType::Flag)
        else {
            return;
        };
        let list = if source.starts_with("Tree:") {
            &mut tree
        } else if source.starts_with("Item:") {
            &mut items
        } else {
            return;
        };
        if !list.contains(source) {
            list.push(source.clone());
        }
    });
    for source in &env.radius_explode_sources {
        if !tree.contains(source) {
            tree.push(source.clone());
        }
    }
    tree.extend(items);
    tree
}

impl GrantedGroups {
    /// Gives the build a group with one explosion gem for each explode source. The group of the
    /// build keeps its place and its settings. Without a source, the group stays unmarked, so
    /// upstream removes it (`CalcSetup.lua:2031-2075`, `:2132-2140`).
    pub(super) fn grant_explosions(&mut self, env: &Env<'_>, data: &GameDataBundle) {
        let sources = explode_sources(env);
        let Some(skill) = data.skill_by_id(SKILL_ID).filter(|_| !sources.is_empty()) else {
            return;
        };
        let index = self
            .groups
            .iter()
            .position(|group| group.source.as_deref() == Some(SOURCE))
            .unwrap_or_else(|| {
                let index = self.push_group();
                self.groups[index].label = Some(LABEL.to_owned());
                self.groups[index].source = Some(SOURCE.to_owned());
                index
            });
        self.groups[index].gems = vec![level_1_gem(skill); sources.len()];
        self.granted[index] = true;
    }
}
