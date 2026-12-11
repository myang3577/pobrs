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

use pob_core::CalcRequest;
use pob_core::build_xml::BuildDocument;
use pob_core::mod_db::ModQueryResult;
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
    let data = Poe1GameData {
        tree,
        data,
        constants,
    };
    calculate_request(doc, &data, &CalcRequest::default()).map(|(out, _)| out)
}

/// Calculates a build, and returns the results of the queries of `request`.
///
/// # Errors
///
/// Returns the errors of [`calculate_build`].
pub fn calculate_request(
    doc: &BuildDocument,
    data: &Poe1GameData<'_>,
    request: &CalcRequest<'_>,
) -> Result<(Poe1CalcOutput, Vec<ModQueryResult>), CalcError> {
    let mut env = setup::build_env(doc, data, request.mode)?;
    let mut out = Poe1CalcOutput::default();
    defence::calculate(&mut env, &mut out);
    offence::calculate(&env, &mut out);
    if request.lists_unpayable_skills {
        offence::list_unpayable_skills(&env, &mut out);
    }
    let query_results = if request.queries.is_empty() {
        Vec::new()
    } else {
        offence::hit::mod_queries::run(&env, &out, request.queries)
    };
    Ok((out, query_results))
}
