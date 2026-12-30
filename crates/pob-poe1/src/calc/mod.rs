//! `PoE` 1 headless calculation pipeline.
//!
//! Follows `CalcSetup`, `CalcPerform`, `CalcDefence`, and `CalcOffence` in `PathOfBuilding`.
//! Known gaps: minions, threshold radius jewels, Abyss timeless jewels, damage over time,
//! ailments,
//! dual-wielding weapon alternation, enemy modifier lists (curses, exposure),
//! and the iterative `TotalEHP` pools (only life, energy
//! shield, and mind over matter are modeled).

mod breakdown;
mod buffs;
mod cluster;
mod config;
pub(crate) mod constants;
mod defense;
mod enemy;
mod error;
mod gear;
mod modlib;
mod offense;
mod output;
mod setup;
mod shrines;

use gear::weapon;

pub use breakdown::{SUPPORTED_BREAKDOWN_STATS, stat_breakdown, stat_breakdown_with};
pub use buffs::gems::{
    has_global_effect, slot_in_active_set, supports_skill, use_second_weapon_set,
};
pub use buffs::{compatible_support_skill_ids, skill_type_id, skill_type_name};
pub use cluster::{
    ClusterNode, ClusterNotablePosition, ClusterSubgraphs, NotablePlace, SubgraphLinks,
    cluster_notable_positions, cluster_subgraphs, expansion_socket_max_size,
    is_child_expansion_socket, legacy_cluster_node_map,
};
pub use constants::Bandit;
pub use defense::gem_stat_requirement;
pub use error::{CalcError, CalcResult};
pub use gear::{
    ItemCardContext, ReplacedJewel, SocketLayout, equipment_off_hand_compatible, item_card,
    item_socket_layout,
};
pub use offense::skill::{gem_states, group_active_skill_entries, group_display_label};
pub use output::Poe1CalcOutput;
use pob_data_gen::game_data::ConfigUsage;
pub use setup::{
    TimelessConqueror, TimelessJewelKind, TimelessModRef, TimelessNodeChange, TimelessScanError,
    TimelessSeedNode, TimelessSeedScan, TimelessSmallPassives, TreeGeometry, active_ascendancy,
    equipment_slot_available, jewel_radii, node_granted_skills, passive_tree_annotations,
    rolled_legion_lines, timeless_conqueror, timeless_jewel_kind, timeless_jewel_kinds,
    timeless_radius_nodes, timeless_radius_nodes_with, unconnected_nodes, unsupported_stat_lines,
};

use std::cell::OnceCell;
use std::collections::BTreeMap;

pub use offense::skill::minions::stats::gem_minion_stats;
use pob_core::build_xml::BuildDocument;
use pob_core::mod_db::{EvalConfig, ModQueries, ModQueryResult, ModStore};
use pob_core::{CalcPurpose, CalcRequest};
use pob_data_gen::constants::Poe1Constants;
use pob_data_gen::game_data::{GameDataBundle, SkillDef};
use pob_data_gen::tree::PassiveTreeData;

use crate::mod_parser::ModParser;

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
        actor_level: None,
        tags: &[],
        source: None,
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
    /// Modifier text parser built from the loaded game data and trees.
    pub parser: &'a ModParser,
}

impl<'a> Poe1GameData<'a> {
    /// Bundles the passive tree, game data, constants, and modifier parser for a calculation.
    #[must_use]
    pub const fn new(
        tree: &'a PassiveTreeData,
        data: &'a GameDataBundle,
        constants: &'a Poe1Constants,
        parser: &'a ModParser,
    ) -> Self {
        Self {
            tree,
            data,
            constants,
            parser,
        }
    }
}

/// What a [`CalcRequest`] gives.
#[derive(Debug, Clone)]
pub struct CalcResponse {
    /// Stats, flags, and text.
    pub output: Poe1CalcOutput,
    /// Results of the queries of the request.
    pub mods: Vec<ModQueryResult>,
    /// How the build uses the config options, if the request asks for it.
    pub config_usage: Option<ConfigUsage>,
    /// What the build gives the cards of items, if the request asks for it.
    pub item_card: Option<ItemCardContext>,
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
    parser: &ModParser,
) -> CalcResult {
    let data = Poe1GameData {
        tree,
        data,
        constants,
        parser,
    };
    calculate_request(doc, &data, &CalcRequest::default()).map(|result| result.output)
}

/// Returns `doc` with the socket groups that the calculation uses: one group for each skill that
/// an item, a passive, or a custom modifier grants, without the groups whose skill nothing grants
/// any more. Upstream keeps these changes in the build (`CalcSetup.lua:1507-1651`). `None` when no
/// group changes.
///
/// # Errors
///
/// Returns the errors of [`calculate_build`].
pub fn with_granted_groups(
    doc: &BuildDocument,
    data: &Poe1GameData<'_>,
) -> Result<Option<BuildDocument>, CalcError> {
    let own_doc = OnceCell::new();
    setup::build_env(
        doc,
        &own_doc,
        data,
        (pob_core::CalcMode::Effective, None, None),
    )?;
    Ok(own_doc.into_inner())
}

/// Calculates a build, and gives what `request` asks for.
///
/// # Errors
///
/// Returns the errors of [`calculate_build`].
pub fn calculate_request(
    doc: &BuildDocument,
    data: &Poe1GameData<'_>,
    request: &CalcRequest<'_>,
) -> Result<CalcResponse, CalcError> {
    calculate_with(doc, data, request, None)
}

/// Calculates like [`calculate_request`], with `jewel` in place of the jewel of its socket.
///
/// # Errors
///
/// Returns the errors of [`calculate_build`].
pub fn calculate_with_replaced_jewel(
    doc: &BuildDocument,
    data: &Poe1GameData<'_>,
    request: &CalcRequest<'_>,
    jewel: ReplacedJewel<'_>,
) -> Result<CalcResponse, CalcError> {
    calculate_with(doc, data, request, Some(jewel))
}

fn calculate_with(
    doc: &BuildDocument,
    data: &Poe1GameData<'_>,
    request: &CalcRequest<'_>,
    replaced: Option<ReplacedJewel<'_>>,
) -> Result<CalcResponse, CalcError> {
    let calcs = request
        .calcs_group
        .and_then(|group| doc.with_calcs_group(group));
    let doc = calcs.as_ref().unwrap_or(doc);
    let own_doc = OnceCell::new();
    let mut env = setup::build_env(
        doc,
        &own_doc,
        data,
        (request.mode, replaced, request.exclude_granted_node),
    )?;
    let mut output = Poe1CalcOutput {
        breakdowns: (request.purpose == CalcPurpose::Calcs).then(Default::default),
        ..Poe1CalcOutput::default()
    };
    defense::calculate(&mut env, &mut output);
    if let Some(exports) = env.party_exports.take() {
        output.party_exports = Some(buffs::party::export::finish(&env, &output, exports));
    }
    let mut queries = ModQueries::new(request);
    let hand_tables = request.purpose != CalcPurpose::Summary;
    offense::calculate(&mut env, hand_tables, &mut output, &mut queries);
    if env.db.flag(&["AdditionalRingSlot"], &EvalConfig::default()) {
        output.set_flag("AdditionalRingSlot", true);
    }
    if request.lists.unpayable_skills {
        offense::list_unpayable_skills(&env, &mut output);
    }
    if request.lists.effects {
        buffs::effect_lists::add_player_lists(&env, &mut output);
    }
    let config_usage = request.config_usage.then(|| config::usage::of_build(&env));
    let item_card = request
        .lists
        .item_card
        .then(|| ItemCardContext::of(&env, &output));
    output.calc_warnings = std::mem::take(&mut env.calc_warnings);
    output.calc_warnings.aspects = active_aspects(&env, &output) > 1;
    Ok(CalcResponse {
        output,
        mods: queries.finish(),
        config_usage,
        item_card,
    })
}

/// The number of Aspect skills that are active (`Build.lua`
/// `AddDisplayStatList`).
fn active_aspects(env: &setup::Env<'_>, output: &Poe1CalcOutput) -> usize {
    let cfg = EvalConfig::default();
    let active = |names: &[&str]| {
        names
            .iter()
            .any(|name| env.db.flag(&[&format!("Condition:{name}")], &cfg))
    };
    let crab = output.stat("CrabBarriersMax") > 0.0 && output.stat("CrabBarriers") > 0.0;
    [
        crab,
        active(&["AspectOfTheSpiderActive"]),
        active(&["CatsAgilityActive", "CatsStealthActive"]),
        active(&["AviansFlightActive", "AviansMightActive"]),
    ]
    .into_iter()
    .filter(|active| *active)
    .count()
}
