//! Allocated passive point counts of the active spec and their upstream point budgets.

use std::collections::HashSet;

use pob_core::Game;
use pob_core::build_xml::{BuildDocument, TreeSpec};
use pob_data_gen::tree::{NodeKind, PassiveTreeData};

use pob_data_gen::constants::GameConstants;

use super::progress::{PlayerProgress, estimate_progress};
use super::{CLUSTER_NODE_ID_MIN, UnifiedCalcOutput, active_spec};
use crate::build_state::active_item_set_ref;

/// Passive points from character levels 2 to 100 (upstream `Build.lua` `99`).
const LEVEL_POINTS: u32 = 99;
/// `PoE` 1 quest passive points (upstream `Build.lua` `23`). Killing all bandits adds one more
/// through the `ExtraPoints` stat.
const POE1_QUEST_POINTS: u32 = 23;
/// `PoE` 2 quest passive points: the points of the last act of upstream `Build.lua`. Upstream also
/// uses it as the weapon set point budget (`maxWeaponSets`).
const POE2_QUEST_POINTS: u32 = 24;
/// Ascendancy point budget of both games.
const MAX_ASCENDANCY_POINTS: u32 = 8;

/// `PoE` 2 weapon set passive point counts and their budget.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct WeaponSetPointCounts {
    /// Allocated nodes of each weapon set (`[set1, set2, set3]`).
    pub used: [usize; 3],
    /// Number of weapon sets shown (`2`, or `3` when set 3 is available or has allocated nodes).
    pub count: usize,
    /// Point budget of each weapon set: the quest points plus the calculated
    /// `PassivePointsToWeaponSetPoints`.
    pub max: u32,
}

/// Allocated passive and ascendancy point counts of a build's active spec, with the point budgets
/// that upstream `Build:EstimatePlayerProgress` shows.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct AllocationCounts {
    /// Allocated passive points (including synthetic cluster jewel nodes, excluding start nodes).
    /// Without a loaded tree this falls back to `total`, which counts class start and ascendancy
    /// nodes too.
    pub points: usize,
    /// Allocated ascendancy points: ascendancy nodes without the start nodes, the `PoE` 1
    /// Ascendant choice nodes, and the `PoE` 2 nodes that cost no point. `PoE` 1 counts the
    /// secondary ascendancy nodes too, as upstream does.
    pub ascendancy: usize,
    /// Allocated secondary ascendancy (`PoE` 1 bloodline) points. Only the warnings read it.
    pub secondary_ascendancy: usize,
    /// Total allocated nodes (including start nodes and cluster jewel nodes).
    pub total: usize,
    /// Passive points that count toward [`Self::max_points`]. It is [`Self::points`] for `PoE` 1.
    /// For `PoE` 2 it is [`Self::points`] less the smaller weapon set count, because the two sets
    /// share their points (upstream `normalPassives`).
    pub budget_points: usize,
    /// Passive point budget: level and quest points plus the calculated `ExtraPoints`. Zero when
    /// no build is open.
    pub max_points: u32,
    /// Ascendancy point budget. Zero when no build is open.
    pub max_ascendancy: u32,
    /// Weapon set point counts and budget. `PoE` 2 only.
    pub weapon_sets: Option<WeaponSetPointCounts>,
    /// The progress that [`Self::budget_points`] need: the point tooltip of upstream.
    pub progress: PlayerProgress,
    /// Gold that the refund of one passive point costs at the character level (upstream
    /// `data.goldRespecPrices`). Zero without game data.
    pub gold_per_point: u32,
    /// Gold that the refund of one ascendancy point costs at the character level: the client
    /// `AscendancyRespecCost` in passive point refunds. Zero without game data.
    pub gold_per_ascendancy_point: u32,
}

impl AllocationCounts {
    /// Gold that the refund of one node costs at the character level.
    #[must_use]
    pub const fn gold_per_node(&self, ascendancy: bool) -> u32 {
        if ascendancy {
            self.gold_per_ascendancy_point
        } else {
            self.gold_per_point
        }
    }

    /// Warnings about points that are over their budgets, and about weapon set points that are
    /// left (upstream `Build:EstimatePlayerProgress`).
    pub(super) fn warnings(&self) -> Vec<String> {
        let mut warnings = Vec::new();
        let max = |budget: u32| usize::try_from(budget).unwrap_or(usize::MAX);
        if self.budget_points > max(self.max_points) {
            warnings.push("You have too many passive points allocated".to_owned());
        }
        if self.ascendancy > max(self.max_ascendancy) {
            warnings.push("You have too many ascendancy points allocated".to_owned());
        }
        if self.secondary_ascendancy > max(self.max_ascendancy) {
            warnings.push("You have too many secondary ascendancy points allocated".to_owned());
        }
        if let Some(sets) = &self.weapon_sets {
            warnings.extend(sets.warnings());
        }
        warnings
    }
}

impl WeaponSetPointCounts {
    /// Points shared across weapon sets (`Build.lua:1030-1034`): a weapon set point is spent once
    /// for a node in every set, so only the most used set costs passive points.
    fn shared_points(&self) -> usize {
        let limit = self.count.min(self.used.len());
        let active = &self.used[..limit];
        let total: usize = active.iter().sum();
        let most = active.iter().copied().max().unwrap_or(0);
        total.saturating_sub(most)
    }

    fn warnings(&self) -> Vec<String> {
        let max = usize::try_from(self.max).unwrap_or(usize::MAX);
        let limit = self.count.min(self.used.len());
        let over: Vec<_> = (0..limit)
            .filter(|&index| self.used[index] > max)
            .map(|index| {
                let count = self.used[index] - max;
                let set = index + 1;
                format!("You have allocated {count} too many weapon set {set} passives")
            })
            .collect();
        if !over.is_empty() {
            return over;
        }
        let most = self.used[..limit].iter().copied().max().unwrap_or(0);
        (0..limit)
            .filter(|&index| self.used[index] < most)
            .map(|index| {
                let available = most - self.used[index];
                let set = index + 1;
                format!("You have {available} Weapon set {set} passives available")
            })
            .collect()
    }
}

/// A whole, nonnegative point stat of `output`. Zero when the stat is missing.
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "the value is limited to the u32 range first"
)]
pub(super) fn point_stat(output: Option<&UnifiedCalcOutput>, name: &str) -> u32 {
    output
        .and_then(|output| output.stat(name))
        .filter(|value| value.is_finite())
        .map_or(0, |value| {
            value.round().clamp(0.0, f64::from(u32::MAX)) as u32
        })
}

/// Weapon set point counts of the allocated nodes `allocated` of `spec`.
fn weapon_set_counts(
    doc: &BuildDocument,
    spec: &TreeSpec,
    allocated: &HashSet<u32>,
    output: Option<&UnifiedCalcOutput>,
) -> WeaponSetPointCounts {
    let used_in = |set: u32| {
        spec.weapon_sets.get(&set).map_or(0, |nodes| {
            nodes
                .iter()
                .filter(|id| allocated.contains(id))
                .collect::<HashSet<_>>()
                .len()
        })
    };
    let used = [used_in(1), used_in(2), used_in(3)];
    let has_third = used[2] > 0
        || active_item_set_ref(doc).is_some_and(|set| set.weapon_set == 3)
        || output.is_some_and(|out| out.flags.get("AdditionalWeaponSet") == Some(&true));
    WeaponSetPointCounts {
        used,
        count: if has_third { 3 } else { 2 },
        max: POE2_QUEST_POINTS.saturating_add(point_stat(output, "PassivePointsToWeaponSetPoints")),
    }
}

/// Counts the allocated nodes of `spec` and returns the counts and the allocated node ids
/// (`PassiveSpec:CountAllocNodes`).
pub(crate) fn count_nodes(
    spec: &TreeSpec,
    tree: Option<&PassiveTreeData>,
) -> (AllocationCounts, HashSet<u32>) {
    let mut seen = HashSet::with_capacity(spec.nodes.len());
    let mut counts = AllocationCounts::default();
    let secondary = |name: &str| {
        tree.is_some_and(|tree| {
            tree.alternate_ascendancies
                .iter()
                .any(|asc| asc.upstream_id == name)
        })
    };
    for &id in &spec.nodes {
        if !seen.insert(id) {
            continue;
        }
        counts.total += 1;
        if let Some(node) = tree.and_then(|t| t.node(id)) {
            if matches!(node.kind, NodeKind::ClassStart | NodeKind::AscendancyStart)
                || node.free_allocate
            {
                continue;
            }
            match &node.ascendancy_name {
                Some(_) if node.multiple_choice_option => {}
                Some(name) if secondary(name) => {
                    counts.secondary_ascendancy += 1;
                    // `PoE` 1 counts them as ascendancy points too; `PoE` 2 has none.
                    counts.ascendancy += 1;
                }
                Some(_) => counts.ascendancy += 1,
                None => counts.points += 1,
            }
        } else if id >= CLUSTER_NODE_ID_MIN {
            counts.points += 1;
        }
    }
    if tree.is_none() {
        counts.points = counts.total;
    }
    (counts, seen)
}

/// Computes the allocated point counts of `doc`'s active spec, their budgets, the progress that
/// they need, and the refund price of a point. `output` is the calculation of `doc`. It gives the
/// `ExtraPoints` and `PassivePointsToWeaponSetPoints` stats; without it they are zero.
/// `constants` gives the refund price; without it the price is zero.
#[must_use]
pub fn allocation_counts(
    doc: &BuildDocument,
    tree: Option<&PassiveTreeData>,
    constants: Option<&GameConstants>,
    output: Option<&UnifiedCalcOutput>,
) -> AllocationCounts {
    let Some(spec) = active_spec(doc) else {
        return AllocationCounts::default();
    };
    let (mut counts, seen) = count_nodes(spec, tree);
    let extra = point_stat(output, "ExtraPoints");
    counts.max_ascendancy = MAX_ASCENDANCY_POINTS;
    counts.budget_points = counts.points;
    match doc.game {
        Game::Poe1 => {
            counts.max_points = LEVEL_POINTS
                .saturating_add(POE1_QUEST_POINTS)
                .saturating_add(extra);
        }
        Game::Poe2 => {
            counts.max_points = LEVEL_POINTS
                .saturating_add(POE2_QUEST_POINTS)
                .saturating_add(extra);
            let sets = weapon_set_counts(doc, spec, &seen, output);
            counts.budget_points = counts.points.saturating_sub(sets.shared_points());
            counts.weapon_sets = Some(sets);
        }
    }
    let budget = u32::try_from(counts.budget_points).unwrap_or(u32::MAX - 1);
    counts.progress = estimate_progress(doc.game, budget, extra);
    if let Some(constants) = constants {
        counts.gold_per_point = constants.gold_respec_price(doc.meta.level);
        counts.gold_per_ascendancy_point =
            counts.gold_per_point * constants.ascendancy_respec_cost();
    }
    counts
}
