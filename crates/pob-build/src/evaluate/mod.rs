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
mod parallel;
mod progress;
mod replaced_jewel;
#[cfg(test)]
mod tree_version_tests;
mod weapon_sets;

use std::collections::BTreeMap;

use pob_core::breakdown::{Breakdowns, FullDpsPart, FullDpsSkillRow};
use pob_core::build_xml::{BuildDocument, PartyExports, TreeSpec};
use pob_core::item::card::ItemCard;
use pob_core::mod_db::ModQueryResult;
use pob_core::skills::choices::SkillChoices;
use pob_core::tree_annotations::PassiveTreeAnnotations;
use pob_core::{
    CalcLists, CalcPurpose, CalcRequest, CalcWarnings, Game, MINION_STAT_PREFIX, SkillState,
};
use pob_data_gen::constants::GameConstants;
use pob_data_gen::display::DisplayData;
use pob_data_gen::game_data::{ConfigUsage, JewelRadiusDef};
use pob_data_gen::tree::PassiveTreeData;
use pob_poe1::calc::ReplacedJewel;
pub use pob_poe2::calc::GroupSpiritReservation;

pub(crate) use allocation::count_nodes;
pub use allocation::{AllocationCounts, WeaponSetPointCounts, allocation_counts};
pub(crate) use auto_level::evaluate_with_auto_level;
pub use calcs_compare::{CalcsSide, calcs_breakdown_differences};
pub use calcs_tab::{
    CalcsView, CellBreakdownPart, CellBreakdownView, calcs_view, sidebar_breakdown,
};
pub(crate) use calcs_tab::{Calculation, calcs_output};
pub use calcs_target::CalcsSkillTarget;
pub(crate) use calcs_target::{calcs_skill_number, check_target};
pub(crate) use display::stat_deltas;
pub use display::{
    BreakdownCellTooltip, BreakdownCellView, BreakdownColumnView, BreakdownTableView,
    BreakdownView, CalcCellView, CalcRowView, CalcSectionView, CalcSubSectionView, SidebarBlocks,
    SidebarRow, SidebarView, SkillMessages, TextSpan, sidebar_view,
};
pub(crate) use granted_groups::sync_granted_groups;
pub use parallel::{CancelToken, WorkProgress};
pub(crate) use parallel::{available_workers, evaluate_parallel};
pub use progress::{Labyrinth, PlayerProgress};
pub(crate) use replaced_jewel::evaluate_with_replaced_jewel;
pub use weapon_sets::{
    FixedWeaponSets, GroupWeaponSets, WEAPON_SWAP_SETS, skill_group_weapon_sets, weapon_set_count,
};

use crate::{BuildError, GameData};

/// What a calculated build gives the cards of items: what the requirements compare with and the
/// effective stats of flasks, charms, and tinctures.
#[derive(Debug, Clone, PartialEq)]
pub enum ItemCardContext {
    /// A `PoE` 1 build.
    Poe1(pob_poe1::calc::ItemCardContext),
    /// A `PoE` 2 build.
    Poe2(pob_poe2::calc::ItemCardContext),
}

impl ItemCardContext {
    /// Puts what the build gives into `card`.
    pub fn apply(&self, card: &mut ItemCard) {
        match self {
            Self::Poe1(context) => context.apply(card),
            Self::Poe2(context) => context.apply(card),
        }
    }
}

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
#[derive(Debug, Clone, PartialEq)]
pub struct UnifiedCalcOutput {
    /// Weapon set used by the calculation for the main skill (`1`, `2`, or `3`).
    pub weapon_set: u32,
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
    pub group_spirit_reservations: Option<Vec<GroupSpiritReservation>>,
    /// Contributions of the skills included in Full DPS, with finite values only.
    pub full_dps_skills: Vec<FullDpsSkillRow>,
    /// Choices of the main skill, when a gem grants it.
    pub skill_choices: Option<SkillChoices>,
    /// Parts of Full DPS with a finite DPS above zero.
    pub full_dps_parts: Vec<FullDpsPart>,
    /// State of the main skill of the player.
    pub skill: SkillState,
    /// State of the skill of the minion of the main skill.
    pub minion_skill: SkillState,
    /// How the build uses the config options. Only [`evaluate_shown_build`] sets it.
    pub config_usage: Option<ConfigUsage>,
    /// Breakdowns of the Calcs tab and the sidebar. Only the calculations of the Calcs tab and
    /// [`evaluate_shown_build`] make them.
    pub breakdowns: Breakdowns,
    /// The buffs that the build exports for party members, with "Export Support" on.
    pub party_exports: Option<PartyExports>,
    /// Problems of the build that the sidebar shows.
    pub calc_warnings: CalcWarnings,
    /// What the build gives the cards of items. Only [`evaluate_shown_build`] sets it.
    pub item_card: Option<ItemCardContext>,
}

impl UnifiedCalcOutput {
    /// Returns an output without stats.
    #[must_use]
    pub fn empty(game: Game) -> Self {
        Self {
            weapon_set: 1,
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
            item_card: None,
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
#[derive(Debug, Clone, PartialEq)]
pub struct PreviewStatDelta {
    /// Stat name, for example `Life` or `TotalDPS`.
    pub stat: String,
    /// Value before toggling the node.
    pub before: f64,
    /// Value after toggling the node.
    pub after: f64,
    /// Difference `after - before`.
    pub delta: f64,
    /// The change as text, for example `+33 Total Life (+0.8%)`.
    pub line: String,
    /// Whether the change is an improvement.
    pub improved: bool,
}

/// Non-mutating stat preview for toggling one passive node.
#[derive(Debug, Clone, PartialEq)]
pub struct NodeDiffPreview {
    /// Passive node ID being previewed.
    pub node_id: u32,
    /// Whether the node would be allocated (`true`) or unallocated (`false`) after toggling.
    pub allocated: bool,
    /// Whether the node is not tree-allocated and is granted by an item (anoint, instill, or
    /// Forbidden jewel pair). When `true`, `deltas` show the stat change from removing it.
    pub granted: bool,
    /// Non-zero changes across key headline stats.
    pub deltas: Vec<PreviewStatDelta>,
    /// Node IDs removed when unallocating `node_id` (empty on allocation).
    pub removed_nodes: Vec<u32>,
}

/// Non-mutating stat preview for equipping an item into a slot.
#[derive(Debug, Clone, PartialEq)]
pub struct ItemDiffPreview {
    /// Target equipment slot name, for example `Belt` or `Weapon 1 Swap`.
    pub slot: String,
    /// Non-zero changes across key headline stats.
    pub deltas: Vec<PreviewStatDelta>,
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
        granted: false,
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
    game_data: &'a GameData,
) -> Result<&'a PassiveTreeData, BuildError> {
    if doc.game != game_data.game {
        return Err(BuildError::GameMismatch {
            build: doc.game,
            data_game: game_data.game,
        });
    }
    let spec_version = active_spec(doc).and_then(|spec| spec.tree_version.as_deref());
    game_data.tree_for_version(spec_version)
}

/// Calculates a build with the engine of its game.
///
/// # Errors
///
/// Returns [`BuildError::GameMismatch`] when `game_data` and `doc` belong to different games,
/// [`BuildError::UnknownTreeVersion`] when the tree of the active spec is missing, and
/// [`BuildError::Calc`] when the engine rejects the build.
pub fn evaluate_build(
    doc: &BuildDocument,
    game_data: &GameData,
) -> Result<UnifiedCalcOutput, BuildError> {
    evaluate_request(doc, game_data, &CalcRequest::default(), None).map(|(output, _)| output)
}

/// Calculates a build while excluding one item-granted passive node (anoint, instill, or
/// Forbidden pair) to preview the stat changes from removing it.
pub(crate) fn evaluate_build_without_granted(
    doc: &BuildDocument,
    game_data: &GameData,
    node_id: u32,
) -> Result<UnifiedCalcOutput, BuildError> {
    let request = CalcRequest {
        exclude_granted_node: Some(node_id),
        ..CalcRequest::default()
    };
    evaluate_request(doc, game_data, &request, None).map(|(output, _)| output)
}

/// Calculates top-level and minion summary stats without per-hand tables or breakdowns, for batch
/// sweeps such as node power and anoint ranking.
pub(crate) fn evaluate_summary(
    doc: &BuildDocument,
    game_data: &GameData,
) -> Result<UnifiedCalcOutput, BuildError> {
    let request = CalcRequest {
        purpose: CalcPurpose::Summary,
        ..CalcRequest::default()
    };
    evaluate_request(doc, game_data, &request, None).map(|(output, _)| output)
}

/// Calculates like [`evaluate_build`], with what the app shows besides the stats: the skills that
/// the player cannot pay, how the build uses the config options, and the breakdowns that the
/// sidebar rows link to. It takes more time.
///
/// # Errors
///
/// Returns the errors of [`evaluate_build`].
pub fn evaluate_shown_build(
    doc: &BuildDocument,
    game_data: &GameData,
) -> Result<UnifiedCalcOutput, BuildError> {
    let request = CalcRequest {
        lists: CalcLists {
            unpayable_skills: true,
            item_card: true,
            ..CalcLists::default()
        },
        config_usage: true,
        purpose: CalcPurpose::Calcs,
        ..CalcRequest::default()
    };
    evaluate_request(doc, game_data, &request, None).map(|(output, _)| output)
}

#[cfg(test)]
thread_local! {
    /// The number of build calculations on this thread.
    pub(crate) static CALCULATIONS: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
}

/// Calculates a build, and returns the results of the queries of `request`. `replaced` takes the
/// place of the jewel of its socket.
fn evaluate_request(
    doc: &BuildDocument,
    game_data: &GameData,
    request: &CalcRequest<'_>,
    replaced: Option<ReplacedJewel<'_>>,
) -> Result<(UnifiedCalcOutput, Vec<ModQueryResult>), BuildError> {
    #[cfg(test)]
    CALCULATIONS.set(CALCULATIONS.get() + 1);
    let tree = resolve_eval_tree(doc, game_data)?;
    let data = &game_data.data;
    let (mut output, results) = match &game_data.constants {
        GameConstants::Poe1(constants) => {
            let game = pob_poe1::calc::Poe1GameData {
                tree,
                data,
                constants,
                parser: game_data.poe1_parser()?,
            };
            let result = match replaced {
                Some(jewel) => {
                    let allocated = replaced_jewel::with_allocated_socket(doc, jewel.socket);
                    let doc = allocated.as_ref().unwrap_or(doc);
                    pob_poe1::calc::calculate_with_replaced_jewel(doc, &game, request, jewel)
                }
                None => pob_poe1::calc::calculate_request(doc, &game, request),
            }
            .map_err(|err| BuildError::Calc(err.to_string()))?;
            (
                poe1_output(
                    result.output,
                    (result.config_usage, result.item_card),
                    if pob_poe1::calc::use_second_weapon_set(doc) {
                        2
                    } else {
                        1
                    },
                ),
                result.mods,
            )
        }
        GameConstants::Poe2(constants) => {
            let game = pob_poe2::calc::Poe2GameData {
                tree,
                data,
                constants,
                parser: game_data.poe2_parser()?,
                conquest_source: replaced.map(|_| doc),
            };
            let socketed = replaced.map(|jewel| replaced_jewel::with_jewel_in_socket(doc, jewel));
            let doc = socketed.as_ref().unwrap_or(doc);
            let mut result = pob_poe2::calc::calculate_request(doc, &game, request)
                .map_err(|err| BuildError::Calc(err.to_string()))?;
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
    (config_usage, item_card): (Option<ConfigUsage>, Option<pob_poe1::calc::ItemCardContext>),
    weapon_set: u32,
) -> UnifiedCalcOutput {
    UnifiedCalcOutput {
        game: Game::Poe1,
        weapon_set,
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
        item_card: item_card.map(ItemCardContext::Poe1),
    }
}

fn poe2_output(result: pob_poe2::calc::CalcResult) -> UnifiedCalcOutput {
    UnifiedCalcOutput {
        game: Game::Poe2,
        weapon_set: result.weapon_set,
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
        item_card: result.item_card.map(ItemCardContext::Poe2),
    }
}

/// Returns the passive tree annotations of `doc`: nodes that items allocate by name, nodes that
/// timeless jewels change, and the radii of socketed jewels.
///
/// # Errors
///
/// Returns [`BuildError::GameMismatch`] when `game_data` and `doc` belong to different games,
/// [`BuildError::UnknownTreeVersion`] when the tree of the active spec is missing, and
/// [`BuildError::Calc`] when the lookup table of a timeless jewel cannot be read.
pub fn passive_tree_annotations(
    doc: &BuildDocument,
    game_data: &GameData,
) -> Result<PassiveTreeAnnotations, BuildError> {
    let tree = resolve_eval_tree(doc, game_data)?;
    match &game_data.constants {
        GameConstants::Poe1(_) => pob_poe1::calc::passive_tree_annotations(
            doc,
            tree,
            &game_data.data,
            game_data.poe1_parser()?,
        )
        .map_err(|err| BuildError::Calc(err.to_string())),
        GameConstants::Poe2(constants) => Ok(pob_poe2::calc::passive_tree_annotations(
            doc,
            pob_poe2::calc::Poe2GameData::new(
                tree,
                &game_data.data,
                constants,
                game_data.poe2_parser()?,
            ),
        )),
    }
}

/// Returns all jewel radii of `game_data` on `tree`, in upstream `data.jewelRadius` order and tree
/// units. `PoE` 1 trees up to 3.15 have the old radii.
#[must_use]
pub fn jewel_radii(game_data: &GameData, tree: &PassiveTreeData) -> Vec<JewelRadiusDef> {
    match game_data.game {
        Game::Poe1 => pob_poe1::calc::jewel_radii(&game_data.data, &tree.tree_version),
        Game::Poe2 => pob_poe2::calc::jewel_radii(&game_data.data),
    }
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
