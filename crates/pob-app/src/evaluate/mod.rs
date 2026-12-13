//! Game-neutral calculation output and dispatch to the game engines.

mod allocation;
#[cfg(test)]
mod allocation_tests;
mod auto_level;
mod calcs_compare;
mod calcs_tab;
mod calcs_target;
mod display;
mod granted_groups;
mod progress;
mod replaced_jewel;
mod stat_value;
#[cfg(test)]
mod tree_version_tests;
mod weapon_sets;

use std::collections::BTreeMap;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::thread;

use pob_core::breakdown::{Breakdowns, FullDpsPart, FullDpsSkillRow, StatBreakdown};
use pob_core::build_xml::{BuildDocument, PartyExports, TreeSpec};
use pob_core::mod_db::ModQueryResult;
use pob_core::skills::choices::SkillChoices;
use pob_core::tree_annotations::PassiveTreeAnnotations;
use pob_core::{
    CalcLists, CalcMode, CalcPurpose, CalcRequest, CalcWarnings, Game, MINION_STAT_PREFIX,
    SkillState,
};
use pob_data_gen::constants::GameConstants;
use pob_data_gen::display::DisplayData;
use pob_data_gen::game_data::ConfigUsage;
use pob_data_gen::tree::PassiveTreeData;
use pob_poe1::calc::ReplacedJewel;
pub use pob_poe2::calc::GroupSpiritReservation;
use serde::{Deserialize, Serialize};

pub(crate) use allocation::count_nodes;
pub use allocation::{AllocationCounts, WeaponSetPointCounts, allocation_counts};
pub(crate) use auto_level::evaluate_with_auto_level;
pub use calcs_compare::{CalcsSide, calcs_breakdown_differences};
pub(crate) use calcs_tab::calcs_output;
pub use calcs_tab::{CalcsView, CellBreakdownPart, CellBreakdownView, calcs_view};
pub use calcs_target::CalcsSkillTarget;
pub(crate) use calcs_target::calcs_skill_number;
use calcs_target::check_target;
pub(crate) use display::stat_deltas;
pub use display::{
    BreakdownTableView, BreakdownView, CalcCellView, CalcRowView, CalcSectionView,
    CalcSubSectionView, SidebarRow, SidebarSection, SidebarView, TextSpan, sidebar_view,
};
pub(crate) use granted_groups::sync_granted_groups;
pub use progress::{Labyrinth, PlayerProgress};
pub(crate) use replaced_jewel::evaluate_with_replaced_jewel;
pub use weapon_sets::{FixedWeaponSets, GroupWeaponSets, skill_group_weapon_sets};

use crate::{AppError, GameBundle};

/// Damage stats of a skill that its minion also has.
const MINION_DAMAGE_STATS: [&str; 8] = [
    "TotalDPS",
    "CombinedDPS",
    "AverageDamage",
    "TotalDot",
    "BleedDPS",
    "IgniteDPS",
    "TotalPoisonDPS",
    "PoisonDPS",
];

/// Calculated `mainOutput` stats of one build, for either game.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct UnifiedCalcOutput {
    /// Whether the calculation used weapon set II for the main skill.
    #[serde(default)]
    pub use_second_weapon_set: bool,
    /// Game the build belongs to.
    pub game: Game,
    /// Numeric stats, for example `Life`.
    pub stats: BTreeMap<String, f64>,
    /// Boolean stats, for example `ChaosInoculation`.
    pub flags: BTreeMap<String, bool>,
    /// Text stats.
    pub strings: BTreeMap<String, String>,
    /// Messages about input that the calculation could not use.
    pub warnings: Vec<String>,
    /// Per-group `PoE` 2 Spirit reservation in active skill set order. `None` for `PoE` 1.
    #[serde(default)]
    pub group_spirit_reservations: Option<Vec<GroupSpiritReservation>>,
    /// Contributions of the skills included in Full DPS, with finite values only.
    #[serde(default)]
    pub full_dps_skills: Vec<FullDpsSkillRow>,
    /// Choices of the main skill, when a gem grants it.
    #[serde(default)]
    pub skill_choices: Option<SkillChoices>,
    /// Parts of Full DPS with a finite DPS above zero.
    #[serde(default)]
    pub full_dps_parts: Vec<FullDpsPart>,
    /// State of the main skill of the player.
    #[serde(default)]
    pub skill: SkillState,
    /// State of the skill of the minion of the main skill.
    #[serde(default)]
    pub minion_skill: SkillState,
    /// How the build uses the config options. Only [`evaluate_shown_build`] sets it.
    #[serde(default)]
    pub config_usage: Option<ConfigUsage>,
    /// Breakdowns of the Calcs tab. Only the calculation of the Calcs tab makes them.
    #[serde(skip)]
    pub breakdowns: Breakdowns,
    /// The buffs that the build exports for party members, with "Export Support" on.
    #[serde(default)]
    pub party_exports: Option<PartyExports>,
    /// Problems of the build that the sidebar shows.
    #[serde(default)]
    pub calc_warnings: CalcWarnings,
}

impl UnifiedCalcOutput {
    /// Returns an output without stats.
    #[must_use]
    pub fn empty(game: Game) -> Self {
        Self {
            use_second_weapon_set: false,
            game,
            stats: BTreeMap::new(),
            flags: BTreeMap::new(),
            strings: BTreeMap::new(),
            warnings: Vec::new(),
            group_spirit_reservations: None,
            full_dps_skills: Vec::new(),
            skill_choices: None,
            full_dps_parts: Vec::new(),
            skill: SkillState::default(),
            minion_skill: SkillState::default(),
            config_usage: None,
            breakdowns: Breakdowns::default(),
            party_exports: None,
            calc_warnings: CalcWarnings::default(),
        }
    }

    /// Returns a numeric stat.
    #[must_use]
    pub fn stat(&self, name: &str) -> Option<f64> {
        self.stats.get(name).copied()
    }

    /// Returns the finite value of the stat `key`. The damage of a skill includes the minion of the
    /// main skill (`Data.lua:196-222`). `FullDPS` already counts the minions.
    pub(crate) fn stat_with_minion(&self, key: &str) -> Option<f64> {
        let is_damage = MINION_DAMAGE_STATS.contains(&key);
        let minion = is_damage.then(|| self.stat(&format!("{MINION_STAT_PREFIX}{key}")));
        let minion = minion.flatten().filter(|value| value.is_finite());
        match self.stat(key) {
            Some(value) => value
                .is_finite()
                .then(|| value + minion.unwrap_or_default()),
            // A skill that only its minion uses.
            None => minion,
        }
    }

    /// Returns all stats as JSON values keyed like a golden `mainOutput`.
    ///
    /// Non-finite numbers have no JSON form. The result omits them.
    #[must_use]
    pub fn to_parity_output(&self) -> BTreeMap<String, serde_json::Value> {
        let numbers = self
            .stats
            .iter()
            .filter_map(|(k, v)| Some((k.clone(), serde_json::Number::from_f64(*v)?.into())));
        let flags = self.flags.iter().map(|(k, v)| (k.clone(), (*v).into()));
        let strings = self
            .strings
            .iter()
            .map(|(k, v)| (k.clone(), v.clone().into()));
        numbers.chain(flags).chain(strings).collect()
    }
}

#[cfg(test)]
impl UnifiedCalcOutput {
    /// `PoE` 1 output with only numeric stats.
    pub(crate) fn poe1_stats<const N: usize>(stats: [(&str, f64); N]) -> Self {
        Self {
            stats: stats.map(|(k, v)| (k.to_owned(), v)).into(),
            ..Self::empty(Game::Poe1)
        }
    }
}

/// Change in one calculated stat when previewing a passive node toggle.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StatDelta {
    /// Stat name, for example `Life` or `TotalDPS`.
    pub stat: String,
    /// Value before toggling the node.
    #[serde(with = "stat_value")]
    pub before: f64,
    /// Value after toggling the node.
    #[serde(with = "stat_value")]
    pub after: f64,
    /// Difference `after - before`.
    #[serde(with = "stat_value")]
    pub delta: f64,
    /// The change as text, for example `+33 Total Life (+0.8%)`.
    pub line: String,
    /// Whether the change is an improvement.
    pub improved: bool,
}

/// Non-mutating stat preview for toggling one passive node.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct NodeDiffPreview {
    /// Passive node ID being previewed.
    pub node_id: u32,
    /// Whether the node would be allocated (`true`) or unallocated (`false`) after toggling.
    pub allocated: bool,
    /// Non-zero changes across key headline stats.
    pub deltas: Vec<StatDelta>,
    /// Node IDs removed when unallocating `node_id` (empty on allocation).
    pub removed_nodes: Vec<u32>,
}

/// Non-mutating stat preview for equipping an item into a slot.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ItemDiffPreview {
    /// Target equipment slot name, for example `Belt` or `Weapon 1 Swap`.
    pub slot: String,
    /// Non-zero changes across key headline stats.
    pub deltas: Vec<StatDelta>,
}

/// Returns the changes of the display stats between two calculations for a passive node.
#[must_use]
pub(crate) fn diff_outputs(
    node_id: u32,
    allocated: bool,
    removed_nodes: Vec<u32>,
    display: &DisplayData,
    (before, after): (&UnifiedCalcOutput, &UnifiedCalcOutput),
) -> NodeDiffPreview {
    NodeDiffPreview {
        node_id,
        allocated,
        deltas: stat_deltas(display, before, after),
        removed_nodes,
    }
}

/// Minimum node ID of synthetic cluster jewel passive nodes (`0x10000`).
pub(crate) const CLUSTER_NODE_ID_MIN: u32 = 65_536;

/// Index in `doc.specs` of the active tree spec, matching the engine's 1-based `activeSpec`
/// fallback to the first spec. It is `None` when the build has no spec.
#[must_use]
pub fn active_spec_index(doc: &BuildDocument) -> Option<usize> {
    let index = usize::try_from(doc.active_spec)
        .ok()
        .and_then(|pos| pos.checked_sub(1))
        .filter(|&i| i < doc.specs.len());
    index.or_else(|| (!doc.specs.is_empty()).then_some(0))
}

/// Returns the active tree spec, matching the engine's 1-based `activeSpec` fallback.
#[must_use]
pub fn active_spec(doc: &BuildDocument) -> Option<&TreeSpec> {
    active_spec_index(doc).and_then(|i| doc.specs.get(i))
}

fn resolve_eval_tree<'a>(
    doc: &BuildDocument,
    bundle: &'a GameBundle,
) -> Result<&'a PassiveTreeData, AppError> {
    if doc.game != bundle.game {
        return Err(AppError::GameMismatch {
            build: doc.game,
            bundle: bundle.game,
        });
    }
    let spec_version = active_spec(doc).and_then(|spec| spec.tree_version.as_deref());
    bundle.tree_for_version(spec_version)
}

/// Calculates a build with the engine of its game.
///
/// # Errors
///
/// Returns [`AppError::GameMismatch`] when `bundle` belongs to another game than `doc`,
/// [`AppError::UnknownTreeVersion`] when `bundle` does not have the tree of the active spec, and
/// [`AppError::Calc`] when the engine rejects the build.
pub fn evaluate_build(
    doc: &BuildDocument,
    bundle: &GameBundle,
) -> Result<UnifiedCalcOutput, AppError> {
    evaluate_request(doc, bundle, &CalcRequest::default(), None).map(|(output, _)| output)
}

/// Calculates top-level and minion summary stats without per-hand tables or breakdowns, for batch
/// sweeps such as node power and anoint ranking.
pub(crate) fn evaluate_summary(
    doc: &BuildDocument,
    bundle: &GameBundle,
) -> Result<UnifiedCalcOutput, AppError> {
    let request = CalcRequest {
        purpose: CalcPurpose::Summary,
        ..CalcRequest::default()
    };
    evaluate_request(doc, bundle, &request, None).map(|(output, _)| output)
}

/// Calculates like [`evaluate_build`], with what the app shows besides the stats: the skills that
/// the player cannot pay, and how the build uses the config options. It takes more time.
///
/// # Errors
///
/// Returns the errors of [`evaluate_build`].
pub fn evaluate_shown_build(
    doc: &BuildDocument,
    bundle: &GameBundle,
) -> Result<UnifiedCalcOutput, AppError> {
    let request = CalcRequest {
        lists: CalcLists {
            unpayable_skills: true,
            ..CalcLists::default()
        },
        config_usage: true,
        ..CalcRequest::default()
    };
    evaluate_request(doc, bundle, &request, None).map(|(output, _)| output)
}

/// Calculates a build, and returns the results of the queries of `request`. `replaced` takes the
/// place of the jewel of its socket.
fn evaluate_request(
    doc: &BuildDocument,
    bundle: &GameBundle,
    request: &CalcRequest<'_>,
    replaced: Option<ReplacedJewel<'_>>,
) -> Result<(UnifiedCalcOutput, Vec<ModQueryResult>), AppError> {
    let tree = resolve_eval_tree(doc, bundle)?;
    let data = &bundle.data;
    let (mut output, results) = match &bundle.constants {
        GameConstants::Poe1(constants) => {
            let game = pob_poe1::calc::Poe1GameData {
                tree,
                data,
                constants,
            };
            let result = match replaced {
                Some(jewel) => {
                    let allocated = replaced_jewel::with_allocated_socket(doc, jewel.socket);
                    let doc = allocated.as_ref().unwrap_or(doc);
                    pob_poe1::calc::calculate_with_replaced_jewel(doc, &game, request, jewel)
                }
                None => pob_poe1::calc::calculate_request(doc, &game, request),
            }
            .map_err(|err| AppError::Calc(err.to_string()))?;
            (
                poe1_output(
                    result.output,
                    result.config_usage,
                    pob_poe1::calc::use_second_weapon_set(doc),
                ),
                result.mods,
            )
        }
        GameConstants::Poe2(constants) => {
            let game = pob_poe2::calc::Poe2GameData {
                tree,
                data,
                constants,
                conquest_source: replaced.map(|_| doc),
            };
            let socketed = replaced.map(|jewel| replaced_jewel::with_jewel_in_socket(doc, jewel));
            let doc = socketed.as_ref().unwrap_or(doc);
            let mut result = pob_poe2::calc::calculate_request(doc, &game, request);
            let mods = std::mem::take(&mut result.mods);
            (poe2_output(result), mods)
        }
    };
    // Upstream has the average hit of an attack for its weapons only.
    if output.skill.has_flag("attack") {
        output.stats.remove("AverageHit");
    }
    Ok((output, results))
}

fn poe1_output(
    out: pob_poe1::calc::Poe1CalcOutput,
    config_usage: Option<ConfigUsage>,
    use_second_weapon_set: bool,
) -> UnifiedCalcOutput {
    UnifiedCalcOutput {
        game: Game::Poe1,
        use_second_weapon_set,
        stats: out.stats,
        flags: out.flags,
        strings: out.text,
        warnings: Vec::new(),
        group_spirit_reservations: None,
        full_dps_skills: finite_full_dps_rows(out.full_dps_skills),
        skill_choices: out.skill_choices,
        full_dps_parts: finite_full_dps_parts(out.full_dps_parts),
        skill: out.skill,
        minion_skill: out.minion_skill,
        config_usage,
        breakdowns: out.breakdowns.unwrap_or_default(),
        party_exports: out.party_exports,
        calc_warnings: out.calc_warnings,
    }
}

fn poe2_output(result: pob_poe2::calc::CalcResult) -> UnifiedCalcOutput {
    UnifiedCalcOutput {
        game: Game::Poe2,
        use_second_weapon_set: result.use_second_weapon_set,
        stats: result.output.numbers,
        flags: result.output.flags,
        strings: result.output.strings,
        warnings: result.warnings,
        group_spirit_reservations: Some(result.output.group_spirit_reservations),
        full_dps_skills: finite_full_dps_rows(result.output.full_dps_skills),
        skill_choices: result.output.skill_choices,
        full_dps_parts: finite_full_dps_parts(result.output.full_dps_parts),
        skill: result.output.skill,
        minion_skill: result.output.minion_skill,
        config_usage: result.config_usage,
        breakdowns: result.output.breakdowns.unwrap_or_default(),
        party_exports: result.output.party_exports,
        calc_warnings: result.output.calc_warnings,
    }
}

/// Returns the passive tree annotations of `doc`: nodes that items allocate by name, nodes that
/// timeless jewels change, and the radii of socketed jewels.
///
/// # Errors
///
/// Returns [`AppError::GameMismatch`] when `bundle` belongs to another game than `doc`,
/// [`AppError::UnknownTreeVersion`] when `bundle` does not have the tree of the active spec, and
/// [`AppError::Calc`] when the lookup table of a timeless jewel cannot be read.
pub fn passive_tree_annotations(
    doc: &BuildDocument,
    bundle: &GameBundle,
) -> Result<PassiveTreeAnnotations, AppError> {
    let tree = resolve_eval_tree(doc, bundle)?;
    match doc.game {
        Game::Poe1 => pob_poe1::calc::passive_tree_annotations(doc, tree, &bundle.data)
            .map_err(|err| AppError::Calc(err.to_string())),
        Game::Poe2 => Ok(pob_poe2::calc::passive_tree_annotations(
            doc,
            tree,
            &bundle.data,
        )),
    }
}

/// Returns the fixed jewel radii (size label to outer radius in tree units) for `bundle`.
#[must_use]
pub fn fixed_jewel_radii(bundle: &GameBundle) -> BTreeMap<String, f64> {
    match bundle.game {
        Game::Poe1 => pob_poe1::calc::fixed_jewel_radii(),
        Game::Poe2 => pob_poe2::calc::fixed_jewel_radii(&bundle.data),
    }
}

/// Returns the calculated output stat keys that support modifier breakdowns for `game`.
#[must_use]
pub const fn supported_breakdown_stats(game: Game) -> &'static [&'static str] {
    match game {
        Game::Poe1 => pob_poe1::calc::SUPPORTED_BREAKDOWN_STATS,
        Game::Poe2 => pob_poe2::calc::SUPPORTED_BREAKDOWN_STATS,
    }
}

/// Drops non-finite breakdowns or rows so JSON IPC never emits `null` for `f64` fields.
pub(crate) fn sanitize_breakdown(mut breakdown: StatBreakdown) -> Option<StatBreakdown> {
    let summary_finite = breakdown.final_value.is_finite()
        && breakdown.base_total.is_finite()
        && breakdown.inc_total.is_finite()
        && breakdown.more_mult.is_finite()
        && breakdown.post_scaling_total.is_finite();
    if !summary_finite {
        return None;
    }
    breakdown.override_value = breakdown.override_value.filter(|v| v.is_finite());
    breakdown.entries.retain(|entry| entry.value.is_finite());
    breakdown
        .components
        .retain(|component| component.value.is_finite());
    Some(breakdown)
}

/// Calculates the modifier breakdown of one `mainOutput` stat for `doc`.
///
/// Returns `Ok(None)` when `stat` is unsupported, absent, or non-finite in the calculation output.
///
/// # Errors
///
/// Returns the errors of [`evaluate_build`].
pub fn stat_breakdown(
    doc: &BuildDocument,
    bundle: &GameBundle,
    stat: &str,
) -> Result<Option<StatBreakdown>, AppError> {
    stat_breakdown_with(doc, bundle, (CalcMode::Effective, None), stat)
}

/// Calculates a breakdown as [`stat_breakdown`] does, in `mode`, with the group `calcs_group` and
/// its Calcs tab choices as the main group, or with the main group when it is `None`.
fn stat_breakdown_with(
    doc: &BuildDocument,
    bundle: &GameBundle,
    target: (CalcMode, Option<usize>),
    stat: &str,
) -> Result<Option<StatBreakdown>, AppError> {
    let tree = resolve_eval_tree(doc, bundle)?;
    let breakdown = match &bundle.constants {
        GameConstants::Poe1(constants) => {
            let data = pob_poe1::calc::Poe1GameData {
                tree,
                data: &bundle.data,
                constants,
            };
            pob_poe1::calc::stat_breakdown_with(doc, &data, target, stat)
                .map_err(|err| AppError::Calc(err.to_string()))?
        }
        GameConstants::Poe2(constants) => {
            let data = pob_poe2::calc::Poe2GameData {
                tree,
                data: &bundle.data,
                constants,
                conquest_source: None,
            };
            pob_poe2::calc::stat_breakdown_with(doc, &data, target, stat)
                .map_err(|err| AppError::Calc(err.to_string()))?
        }
    };
    Ok(breakdown.and_then(sanitize_breakdown))
}

/// Calculates the modifier breakdown of one stat of `doc` with the main skill of `target`, without
/// changing `doc`.
///
/// # Errors
///
/// Returns the errors of [`calcs_view`] and [`stat_breakdown`].
pub fn stat_breakdown_for_target(
    doc: &BuildDocument,
    bundle: &GameBundle,
    stat: &str,
    target: &CalcsSkillTarget,
) -> Result<Option<StatBreakdown>, AppError> {
    resolve_eval_tree(doc, bundle)?;
    check_target(doc, bundle, target)?;
    stat_breakdown_with(doc, bundle, (target.mode, target.group_index), stat)
}

/// Keeps the Full DPS rows whose values are all finite, as JSON has no form for the others.
fn finite_full_dps_rows(mut rows: Vec<FullDpsSkillRow>) -> Vec<FullDpsSkillRow> {
    rows.retain(|row| {
        [
            row.count,
            row.hit_dps,
            row.dot_dps,
            row.combined_dps,
            row.share_percent,
        ]
        .iter()
        .all(|value| value.is_finite())
    });
    rows
}

/// Keeps the Full DPS parts whose values are finite.
fn finite_full_dps_parts(mut parts: Vec<FullDpsPart>) -> Vec<FullDpsPart> {
    parts.retain(|part| part.dps.is_finite() && part.count.is_finite());
    parts
}

/// Worker threads that one evaluation request uses on this host: the hardware parallelism, at
/// most `max`.
pub(crate) fn available_workers(max: usize) -> usize {
    thread::available_parallelism()
        .map_or(1, usize::from)
        .min(max)
}

/// Evaluates every item on up to `workers` threads that take the next item when they are free.
/// Each thread makes its own state with `init` once. Items without a result are skipped. The
/// order of the results depends on the thread scheduling.
pub(crate) fn evaluate_parallel<'i, T, S, R>(
    items: &'i [T],
    workers: usize,
    init: impl Fn() -> S + Sync,
    evaluate: impl Fn(&mut S, &'i T) -> Option<R> + Sync,
) -> Vec<R>
where
    T: Sync,
    R: Send,
{
    if items.is_empty() {
        return Vec::new();
    }
    let workers = workers.min(items.len()).max(1);
    let next = AtomicUsize::new(0);
    let work = || {
        let mut state = init();
        let mut results = Vec::new();
        while let Some(item) = items.get(next.fetch_add(1, Ordering::Relaxed)) {
            results.extend(evaluate(&mut state, item));
        }
        results
    };
    if workers == 1 {
        return work();
    }
    thread::scope(|scope| {
        let handles: Vec<_> = (0..workers).map(|_| scope.spawn(work)).collect();
        handles
            .into_iter()
            .filter_map(|handle| handle.join().ok())
            .flatten()
            .collect()
    })
}
