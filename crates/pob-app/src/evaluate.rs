//! Game-neutral calculation output and dispatch to the game engines.

use std::borrow::Cow;
use std::collections::{BTreeMap, HashSet};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::thread;

use pob_core::Game;
use pob_core::breakdown::{FullDpsSkillRow, StatBreakdown};
use pob_core::build_xml::{BuildDocument, SkillGroup, TreeSpec};
use pob_core::tree_annotations::PassiveTreeAnnotations;
use pob_data_gen::tree::{NodeKind, PassiveTreeData};
pub use pob_poe2::calc::GroupSpiritReservation;
use serde::{Deserialize, Serialize};

use crate::{AppError, GameBundle, group_active_skill_options};

/// Calculated `mainOutput` stats of one build, for either game.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct UnifiedCalcOutput {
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
}

impl UnifiedCalcOutput {
    /// Returns a numeric stat.
    #[must_use]
    pub fn stat(&self, name: &str) -> Option<f64> {
        self.stats.get(name).copied()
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
            game: Game::Poe1,
            stats: stats.map(|(k, v)| (k.to_owned(), v)).into(),
            flags: BTreeMap::new(),
            strings: BTreeMap::new(),
            warnings: Vec::new(),
            group_spirit_reservations: None,
            full_dps_skills: Vec::new(),
        }
    }
}

/// Key stats reported in passive node and item hover diff previews.
const DIFF_STATS: &[&str] = &[
    "TotalDPS",
    "CombinedDPS",
    "FullDPS",
    "BleedDPS",
    "IgniteDPS",
    "PoisonDPS",
    "TotalDotDPS",
    "Life",
    "EnergyShield",
    "Ward",
    "Mana",
    "Spirit",
    "Armour",
    "Evasion",
    "TotalEHP",
    "Str",
    "Dex",
    "Int",
    "FireResist",
    "ColdResist",
    "LightningResist",
    "ChaosResist",
    "BlockChance",
    "SpellBlockChance",
    "SpellSuppressionChance",
    "MovementSpeedMod",
];

/// Change in one calculated stat when previewing a passive node toggle.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StatDelta {
    /// Stat name, for example `Life` or `TotalDPS`.
    pub stat: String,
    /// Value before toggling the node.
    pub before: f64,
    /// Value after toggling the node.
    pub after: f64,
    /// Difference `after - before`.
    pub delta: f64,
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

/// Computes non-zero headline stat changes between two calculation outputs.
#[must_use]
pub(crate) fn diff_stat_deltas(
    before: &UnifiedCalcOutput,
    after: &UnifiedCalcOutput,
) -> Vec<StatDelta> {
    DIFF_STATS
        .iter()
        .filter_map(|&key| {
            let raw_prev = before.stat(key);
            let raw_next = after.stat(key);
            if raw_prev.is_some_and(|v| !v.is_finite()) || raw_next.is_some_and(|v| !v.is_finite())
            {
                return None;
            }
            if key == "TotalEHP" && (raw_prev.is_none() || raw_next.is_none()) {
                return None;
            }
            if raw_prev.is_none() && raw_next.is_none() {
                return None;
            }
            let prev_val = raw_prev.unwrap_or(0.0);
            let next_val = raw_next.unwrap_or(0.0);
            let delta = next_val - prev_val;
            (delta.abs() > 1e-6).then(|| StatDelta {
                stat: key.to_owned(),
                before: prev_val,
                after: next_val,
                delta,
            })
        })
        .collect()
}

/// Computes non-zero headline stat changes between two calculation outputs for a passive node.
#[must_use]
pub(crate) fn diff_outputs(
    node_id: u32,
    allocated: bool,
    removed_nodes: Vec<u32>,
    before: &UnifiedCalcOutput,
    after: &UnifiedCalcOutput,
) -> NodeDiffPreview {
    NodeDiffPreview {
        node_id,
        allocated,
        deltas: diff_stat_deltas(before, after),
        removed_nodes,
    }
}

/// Minimum node ID of synthetic cluster jewel passive nodes (`0x10000`).
pub(crate) const CLUSTER_NODE_ID_MIN: u32 = 65_536;

/// Allocated passive and ascendancy point counts of a build's active spec.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct AllocationCounts {
    /// Allocated passive points (including synthetic cluster jewel nodes, excluding start nodes).
    /// Without a loaded tree this falls back to `total`, which counts class start and ascendancy
    /// nodes too.
    pub points: usize,
    /// Allocated ascendancy points (excluding ascendancy start nodes).
    pub ascendancy: usize,
    /// Total allocated nodes (including start nodes and cluster jewel nodes).
    pub total: usize,
}

/// Computes passive points, ascendancy points, and total allocated nodes for `doc`'s active spec.
#[must_use]
pub fn allocation_counts(doc: &BuildDocument, tree: Option<&PassiveTreeData>) -> AllocationCounts {
    let Some(spec) = active_spec(doc) else {
        return AllocationCounts::default();
    };
    let mut seen = HashSet::with_capacity(spec.nodes.len());
    let mut counts = AllocationCounts::default();
    for &id in &spec.nodes {
        if !seen.insert(id) {
            continue;
        }
        counts.total += 1;
        if let Some(node) = tree.and_then(|t| t.node(id)) {
            if matches!(node.kind, NodeKind::ClassStart | NodeKind::AscendancyStart) {
                continue;
            }
            if node.ascendancy_name.is_some() {
                counts.ascendancy += 1;
            } else {
                counts.points += 1;
            }
        } else if id >= CLUSTER_NODE_ID_MIN {
            counts.points += 1;
        }
    }
    if tree.is_none() {
        counts.points = counts.total;
    }
    counts
}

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
    Ok(bundle.tree_for_version(spec_version))
}

/// Calculates a build with the engine of its game.
///
/// # Errors
///
/// Returns [`AppError::GameMismatch`] when `bundle` belongs to another game than `doc`, and
/// [`AppError::Calc`] when the engine rejects the build.
pub fn evaluate_build(
    doc: &BuildDocument,
    bundle: &GameBundle,
) -> Result<UnifiedCalcOutput, AppError> {
    let tree = resolve_eval_tree(doc, bundle)?;
    match doc.game {
        Game::Poe1 => {
            let out = pob_poe1::calc::calculate_build_with_constants(
                doc,
                tree,
                &bundle.data,
                bundle.constants.as_ref(),
            )
            .map_err(|err| AppError::Calc(err.to_string()))?;
            Ok(UnifiedCalcOutput {
                game: Game::Poe1,
                stats: out.stats,
                flags: out.flags,
                strings: out.text,
                warnings: Vec::new(),
                group_spirit_reservations: None,
                full_dps_skills: finite_full_dps_rows(out.full_dps_skills),
            })
        }
        Game::Poe2 => {
            let result = match bundle.constants.as_ref() {
                Some(constants) => pob_poe2::calc::calculate_build_with_constants(
                    doc,
                    tree,
                    &bundle.data,
                    constants,
                ),
                None => pob_poe2::calc::calculate_build(doc, tree, &bundle.data),
            };
            Ok(UnifiedCalcOutput {
                game: Game::Poe2,
                stats: result.output.numbers,
                flags: result.output.flags,
                strings: result.output.strings,
                warnings: result.warnings,
                group_spirit_reservations: Some(result.output.group_spirit_reservations),
                full_dps_skills: finite_full_dps_rows(result.output.full_dps_skills),
            })
        }
    }
}

/// Returns the passive tree annotations of `doc`: nodes that items allocate by name, nodes that
/// timeless jewels change, and the radii of socketed jewels.
///
/// A bundle of another game has no annotations for the build, so the result is empty.
#[must_use]
pub fn passive_tree_annotations(
    doc: &BuildDocument,
    bundle: &GameBundle,
) -> PassiveTreeAnnotations {
    let Ok(tree) = resolve_eval_tree(doc, bundle) else {
        return PassiveTreeAnnotations::default();
    };
    match doc.game {
        Game::Poe1 => pob_poe1::calc::passive_tree_annotations(doc, tree, &bundle.data),
        Game::Poe2 => pob_poe2::calc::passive_tree_annotations(doc, tree, &bundle.data),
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
/// Returns [`AppError::GameMismatch`] when `bundle` belongs to another game than `doc`, and
/// [`AppError::Calc`] when the engine rejects the build.
pub fn stat_breakdown(
    doc: &BuildDocument,
    bundle: &GameBundle,
    stat: &str,
) -> Result<Option<StatBreakdown>, AppError> {
    let tree = resolve_eval_tree(doc, bundle)?;
    let breakdown = match doc.game {
        Game::Poe1 => {
            let data = pob_poe1::calc::Poe1GameData {
                tree,
                data: &bundle.data,
                constants: bundle.constants.as_ref(),
            };
            pob_poe1::calc::stat_breakdown(doc, &data, stat)
                .map_err(|err| AppError::Calc(err.to_string()))?
        }
        Game::Poe2 => {
            let data = pob_poe2::calc::Poe2GameData {
                tree,
                data: &bundle.data,
                constants: bundle.constants.as_ref(),
            };
            pob_poe2::calc::stat_breakdown(doc, &data, stat)
                .map_err(|err| AppError::Calc(err.to_string()))?
        }
    };
    Ok(breakdown.and_then(sanitize_breakdown))
}

/// Skill that the Calcs view calculates in place of the build's main skill. `None` fields keep
/// the values of the build.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct CalcsSkillTarget {
    /// Zero-based skill group index in the active skill set.
    pub group_index: Option<usize>,
    /// 1-based index of the active skill in the group, as in `main_active_skill`.
    pub active_skill: Option<u32>,
    /// 1-based part of the active skill.
    pub skill_part: Option<u32>,
}

fn invalid(message: String) -> AppError {
    AppError::InvalidInput(message)
}

fn clamped_index(raw: u32, len: usize) -> usize {
    usize::try_from(raw).unwrap_or(1).clamp(1, len) - 1
}

/// Applies the active skill and skill part of `target` to the group that it inspects.
fn apply_group_target(
    game: Game,
    bundle: &GameBundle,
    group: &mut SkillGroup,
    target: &CalcsSkillTarget,
) -> Result<(), AppError> {
    let options = group_active_skill_options(game, Some(&bundle.data), group);
    let selected = if let Some(active) = target.active_skill {
        let count = options.len();
        let index = usize::try_from(active)
            .ok()
            .and_then(|v| v.checked_sub(1))
            .filter(|&i| i < count)
            .ok_or_else(|| invalid(format!("active skill {active} is not in 1..={count}")))?;
        group.main_active_skill = active;
        Some(index)
    } else {
        (!options.is_empty()).then(|| clamped_index(group.main_active_skill, options.len()))
    };
    let Some(part) = target.skill_part else {
        return Ok(());
    };
    let option = selected
        .and_then(|i| options.get(i))
        .ok_or_else(|| invalid("the skill group has no active skill".to_owned()))?;
    let gem_idx = option.gem_index;
    let gem = group
        .gems
        .get_mut(gem_idx)
        .ok_or_else(|| invalid(format!("gem {gem_idx} is not in the skill group")))?;
    let max_part = option.part_count.max(1);
    if part == 0 || part > max_part {
        return Err(invalid(format!(
            "skill part {part} is not in 1..={max_part}"
        )));
    }
    gem.skill_part = Some(part);
    Ok(())
}

/// Returns `doc` with the main skill of `target`. A default target borrows `doc` unchanged.
fn targeted_doc<'a>(
    doc: &'a BuildDocument,
    bundle: &GameBundle,
    target: &CalcsSkillTarget,
) -> Result<Cow<'a, BuildDocument>, AppError> {
    if *target == CalcsSkillTarget::default() {
        return Ok(Cow::Borrowed(doc));
    }
    let mut copy = doc.clone();
    let set_index = copy
        .skill_sets
        .iter()
        .position(|set| set.id == copy.active_skill_set)
        .unwrap_or(0);
    let groups = copy
        .skill_sets
        .get_mut(set_index)
        .map_or(&mut [][..], |set| set.groups.as_mut_slice());
    let group_count = groups.len();
    let group_index = target.group_index.unwrap_or_else(|| {
        if copy.game == Game::Poe1 && group_count > 0 {
            clamped_index(copy.meta.main_socket_group, group_count)
        } else {
            usize::try_from(copy.meta.main_socket_group)
                .ok()
                .and_then(|pos| pos.checked_sub(1))
                .unwrap_or(usize::MAX)
        }
    });
    let group = groups.get_mut(group_index).ok_or_else(|| {
        invalid(format!(
            "skill group {group_index} is not in 0..{group_count}"
        ))
    })?;
    apply_group_target(copy.game, bundle, group, target)?;
    copy.meta.main_socket_group = u32::try_from(group_index + 1)
        .map_err(|_| invalid(format!("skill group {group_index} is too large")))?;
    if copy.game == Game::Poe2 {
        pob_poe2::calc::apply_adopted_group_target(&mut copy, &bundle.data);
    }
    Ok(Cow::Owned(copy))
}

/// Calculates `doc` with the main skill of `target`, without changing `doc`.
///
/// # Errors
///
/// Returns [`AppError::InvalidInput`] when `target` selects a group, active skill, or skill part
/// that does not exist, and the errors of [`evaluate_build`].
pub fn evaluate_calcs_target(
    doc: &BuildDocument,
    bundle: &GameBundle,
    target: &CalcsSkillTarget,
) -> Result<UnifiedCalcOutput, AppError> {
    resolve_eval_tree(doc, bundle)?;
    evaluate_build(&*targeted_doc(doc, bundle, target)?, bundle)
}

/// Calculates the modifier breakdown of one stat of `doc` with the main skill of `target`, without
/// changing `doc`.
///
/// # Errors
///
/// Returns the errors of [`evaluate_calcs_target`] and [`stat_breakdown`].
pub fn stat_breakdown_for_target(
    doc: &BuildDocument,
    bundle: &GameBundle,
    stat: &str,
    target: &CalcsSkillTarget,
) -> Result<Option<StatBreakdown>, AppError> {
    resolve_eval_tree(doc, bundle)?;
    stat_breakdown(&*targeted_doc(doc, bundle, target)?, bundle, stat)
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
