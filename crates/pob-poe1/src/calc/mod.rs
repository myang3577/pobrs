//! `PoE` 1 headless calculation pipeline.
//!
//! Follows `CalcSetup`, `CalcPerform`, `CalcDefence`, and `CalcOffence` in `PathOfBuilding`.
//! Known gaps: minions, threshold radius jewels, Abyss timeless jewels, damage over time,
//! ailments,
//! dual-wielding weapon alternation, enemy modifier lists (curses, exposure),
//! and the iterative `TotalEHP` pools (only life, energy
//! shield, and mind over matter are modelled).

mod breakdown;
mod buffs;
mod cluster;
mod config;
pub(crate) mod constants;
mod defence;
mod enemy;
mod error;
mod gear;
mod modlib;
mod offence;
mod output;
mod setup;
mod shrines;

use gear::weapon;

pub use breakdown::{SUPPORTED_BREAKDOWN_STATS, stat_breakdown};
pub use buffs::compatible_support_skill_ids;
pub use cluster::{
    ClusterNode, ClusterSubgraphs, SubgraphLinks, cluster_subgraphs, expansion_socket_max_size,
    is_child_expansion_socket,
};
pub use defence::gem_stat_requirement;
pub use error::{CalcError, CalcResult};
pub use offence::skill::{group_active_skill_entries, group_active_skill_names};
pub use output::Poe1CalcOutput;
pub use setup::{
    TimelessConqueror, TimelessJewelKind, TimelessModRef, TimelessNodeChange, TimelessScanError,
    TimelessSeedNode, TimelessSeedScan, TreeGeometry, passive_tree_annotations,
    timeless_jewel_kind, timeless_jewel_kinds, timeless_radius_nodes, timeless_radius_nodes_with,
};

use std::collections::BTreeMap;

use pob_core::build_xml::BuildDocument;
use pob_data_gen::constants::Poe1Constants;
use pob_data_gen::game_data::{GameDataBundle, SkillDef};
use pob_data_gen::tree::PassiveTreeData;

/// Stat values of `skill` at gem `level` and `quality` without other gems, items, or level
/// bonuses: upstream `calcLib.buildSkillInstanceStats`.
#[must_use]
pub fn gem_instance_stats(
    skill: &SkillDef,
    level: u32,
    quality: u32,
    constants: &Poe1Constants,
) -> BTreeMap<String, f64> {
    let gem = buffs::gems::GemEffect {
        skill,
        level,
        quality,
        enable_global: true,
        skill_part: None,
        skill_mine_count: None,
        skill_stage_count: None,
        skill_minion_item_set: None,
    };
    buffs::gems::level_stats(&gem, constants)
}

/// Data for the active `PoE` 1 passive tree and calculation.
#[derive(Debug, Clone, Copy)]
pub struct Poe1GameData<'a> {
    /// Passive tree selected for the build's active spec.
    pub tree: &'a PassiveTreeData,
    /// Item, gem, and skill definitions.
    pub data: &'a GameDataBundle,
    /// Character, monster, and skill stat constants.
    pub constants: &'a Poe1Constants,
}

/// Calculates the `mainOutput` stats of the active build configuration.
///
/// # Errors
///
/// Returns an error when the document is not a `PoE` 1 build or its class cannot be found in the
/// passive tree.
pub fn calculate_build(
    doc: &BuildDocument,
    tree: &PassiveTreeData,
    data: &GameDataBundle,
    constants: &Poe1Constants,
) -> CalcResult {
    let mut env = setup::build_env(doc, tree, data, constants)?;
    let mut out = Poe1CalcOutput::default();
    defence::calculate(&mut env, &mut out);
    offence::calculate(&env, &mut out);
    if !data.config_options.is_empty() {
        out.visible_config_options = visible_config_options(&env);
    }
    Ok(out)
}

fn visible_config_options(env: &setup::Env<'_>) -> Vec<String> {
    use buffs::gems::{active_skill_set, slot_in_active_set, use_second_weapon_set};
    use offence::skill::MainSkill;
    use pob_data_gen::game_data::ConfigVisibility;

    let main = MainSkill::resolve(env);
    let cfg = main
        .as_ref()
        .map_or_else(Default::default, MainSkill::config);
    let has_minion = main.as_ref().is_some_and(MainSkill::has_minion);
    let mut visibility = ConfigVisibility::new(
        pob_core::Game::Poe1,
        &env.db,
        &env.enemy_db,
        &cfg,
        has_minion,
    );
    let second = use_second_weapon_set(env.doc);
    for group in active_skill_set(env.doc)
        .into_iter()
        .flat_map(|set| &set.groups)
        .filter(|group| group.enabled && slot_in_active_set(group.slot.as_deref(), second))
    {
        visibility.record_group(env.data, group);
        for (skill, _) in MainSkill::resolve_group_all(env, group) {
            visibility.record_skill(&skill.config_skill(&skill.mod_db(env)));
        }
    }
    if let Some(main) = main {
        visibility.record_main_skill(&main.config_skill(&main.mod_db(env)));
    }
    visibility.visible_options(env.doc, &env.data.config_options)
}
