//! The explosions of the enemies that the player kills, and their socket group, which upstream
//! adds to a build with a passive or an item that lets enemies explode (`CalcSetup.lua:2031-2075`).

use pob_core::build_xml::{BuildDocument, SkillGroup};
use pob_core::mod_db::{ModStore, ModType};
use pob_data_gen::game_data::GameDataBundle;

use super::level_1_gem;
use crate::calc::skill::{active_skill_set, active_skill_set_mut};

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

/// The sources of the `CanExplode` modifiers of the player: the passives and the items that let
/// enemies explode, in the order of their modifiers (`CalcSetup.lua:335-337`, `:1285-1287`).
/// Other modifiers, such as custom ones, are no source. The explosion gem at index `n` of the
/// group uses the source at index `n`.
pub(in crate::calc) fn explode_sources(db: &dyn ModStore) -> Vec<String> {
    let mut sources: Vec<String> = Vec::new();
    db.visit_mods("CanExplode", &mut |modifier| {
        if modifier.mod_type == ModType::Flag
            && let Some(source) = &modifier.source
            && (source.starts_with("Tree:") || source.starts_with("Item:"))
            && !sources.contains(source)
        {
            sources.push(source.clone());
        }
    });
    sources
}

/// Gives the build a group with one explosion gem for each explode source. The group of the build
/// keeps its place and its settings. `None` when the build has no source, or when the group has
/// these gems already.
pub(in crate::calc) fn with_explode_group(
    doc: &BuildDocument,
    db: &dyn ModStore,
    data: &GameDataBundle,
) -> Option<BuildDocument> {
    let sources = explode_sources(db);
    if sources.is_empty() {
        return None;
    }
    let skill = data.skill_by_id(SKILL_ID)?;
    let gems = vec![level_1_gem(skill); sources.len()];
    let is_explode = |group: &SkillGroup| group.source.as_deref() == Some(SOURCE);
    let saved = active_skill_set(doc)?
        .groups
        .iter()
        .find(|group| is_explode(group));
    if saved.is_some_and(|group| group.gems == gems) {
        return None;
    }
    let mut doc = doc.clone();
    let groups = &mut active_skill_set_mut(&mut doc)?.groups;
    let index = groups.iter().position(is_explode).unwrap_or_else(|| {
        groups.push(SkillGroup {
            label: Some(LABEL.to_owned()),
            source: Some(SOURCE.to_owned()),
            enabled: true,
            main_active_skill: 1,
            main_active_skill_calcs: 1,
            ..SkillGroup::default()
        });
        groups.len() - 1
    });
    groups[index].gems = gems;
    Some(doc)
}
