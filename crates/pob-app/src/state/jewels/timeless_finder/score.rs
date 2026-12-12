//! Score of one seed (`searchSingleSocket` of `FindTimelessJewel` in `TreeTab.lua`).

use std::cmp::Ordering;
use std::collections::HashSet;

use pob_poe1::calc::{TimelessModRef, TimelessSeedNode, TimelessSeedScan, TimelessSmallPassives};

use super::totals::{MILITANT_FAITH, PROTECTED_DEVOTION_WEIGHT, TotalStat, total_stat};
use super::types::TimelessModFilter;

/// Least score of each filter while Militant Faith protects some allocated notables.
const PROTECTED_MIN_SCORE: f64 = 1.0;

/// A filter of the search with its scoring rule.
pub(super) struct Wanted {
    pub(super) mod_id: String,
    pub(super) weight: f64,
    second_weight: f64,
    min_count: usize,
    /// Least score (`minimumWeights`), if any.
    min_score: Option<f64>,
    /// The rule of a total filter, and the small passives that the scan reads.
    total: Option<(&'static TotalStat, TimelessSmallPassives)>,
}

impl Wanted {
    fn new(filter: &TimelessModFilter, jewel_type: u8, scan: &TimelessSeedScan<'_>) -> Self {
        Self {
            mod_id: filter.mod_id.clone(),
            weight: filter.weight,
            second_weight: filter.second_weight,
            min_count: filter.min_count,
            min_score: None,
            total: total_stat(jewel_type)
                .filter(|total| total.id == filter.mod_id)
                .map(|total| (total, scan.small_passives())),
        }
    }

    fn matches(&self, id: &str) -> bool {
        match self.total {
            Some((total, _)) => total.has_member(id),
            None => self.mod_id == id,
        }
    }

    /// Score of the filter from its matches: their sum, or the rule of a total filter.
    fn score(&self, count: usize, hits: f64) -> f64 {
        match self.total {
            Some((total, smalls)) => total.score(self.weight, count, smalls),
            None => hits,
        }
    }
}

/// Score of one match: the weights times the rolls of a Glorious Vanity or Abyss passive
/// (`nodeWeight * roll1 + nodeWeight2 * roll2`). A passive without rolls scores the first weight.
pub(super) fn hit_score([weight, second_weight]: [f64; 2], found: &TimelessModRef<'_>) -> f64 {
    let [first, second] = found.rolls;
    weight * first.unwrap_or(1.0) + second.map_or(0.0, |roll| second_weight * roll)
}

/// What the search protects with Militant Faith.
pub(super) struct ProtectedNotables {
    /// Number of protected notables.
    pub(super) protected: usize,
    /// Number of allocated notables in the radius (`allocatedNodesInRadiusCount`).
    pub(super) allocated: usize,
}

/// The filters of a search. With protected notables, Militant Faith counts their Devotion when no
/// filter does, and each filter needs a score of at least 1 while some allocated notables in the
/// radius are not protected and the filters are fewer than them.
pub(super) fn wanted_filters(
    filters: &[TimelessModFilter],
    jewel_type: u8,
    scan: &TimelessSeedScan<'_>,
    protection: &ProtectedNotables,
) -> Vec<Wanted> {
    let mut wanted: Vec<Wanted> = filters
        .iter()
        .map(|filter| Wanted::new(filter, jewel_type, scan))
        .collect();
    if jewel_type != MILITANT_FAITH || protection.protected == 0 {
        return wanted;
    }
    if protection.protected < protection.allocated && wanted.len() < protection.allocated {
        for filter in &mut wanted {
            filter.min_score = Some(PROTECTED_MIN_SCORE);
        }
    }
    if let Some(devotion) = total_stat(jewel_type)
        && !wanted.iter().any(|filter| filter.mod_id == devotion.id)
    {
        wanted.push(Wanted {
            mod_id: devotion.id.to_owned(),
            weight: PROTECTED_DEVOTION_WEIGHT,
            second_weight: 0.0,
            min_count: 0,
            min_score: None,
            total: Some((devotion, TimelessSmallPassives::default())),
        });
    }
    wanted
}

/// A tree passive that gets the Legion passive of a filter.
pub(super) struct Hit<'a> {
    pub(super) node_id: u32,
    pub(super) filter: usize,
    pub(super) found: TimelessModRef<'a>,
    /// Score of the match.
    pub(super) score: f64,
}

/// Score of one seed before its stat lines are read.
pub(super) struct SeedScore<'a> {
    pub(super) seed: u32,
    pub(super) total_score: f64,
    pub(super) hits: Vec<Hit<'a>>,
}

/// Allocated passives that a seed must not change (`protectedNodes`).
pub(super) struct Protection {
    nodes: HashSet<u32>,
    /// Whether any change of a protected passive drops the seed (Reclaimed Malevolence), or
    /// only a replacement (Militant Faith).
    any_change: bool,
}

impl Protection {
    pub(super) fn new(nodes: &[u32], any_change: bool) -> Self {
        Self {
            nodes: nodes.iter().copied().collect(),
            any_change,
        }
    }

    /// Whether the change of `node` drops the seed.
    pub(super) fn breaks(&self, node: &TimelessSeedNode<'_>) -> bool {
        self.nodes.contains(&node.node_id)
            && (self.any_change || node.mods.iter().any(|found| found.replaces))
    }
}

/// Matches of one seed, or `None` when its score is not positive, a filter has fewer matches
/// than its `min_count` or a lower score than its least score, or the seed changes a protected
/// passive.
pub(super) fn score_seed<'a>(
    scan: &TimelessSeedScan<'a>,
    (wanted, protection): (&[Wanted], &Protection),
    seed: u32,
) -> Option<SeedScore<'a>> {
    let mut counts = vec![(0_usize, 0.0); wanted.len()];
    let mut hits = Vec::new();
    for node in scan.seed_nodes(seed) {
        if protection.breaks(&node) {
            return None;
        }
        for (filter, (want, (count, sum))) in wanted.iter().zip(&mut counts).enumerate() {
            let Some(found) = node.mods.iter().find(|found| want.matches(&found.def.id)) else {
                continue;
            };
            let score = hit_score([want.weight, want.second_weight], found);
            *count += 1;
            *sum += score;
            hits.push(Hit {
                node_id: node.node_id,
                filter,
                found: *found,
                score,
            });
        }
    }
    let mut total_score = 0.0;
    for (want, &(count, sum)) in wanted.iter().zip(&counts) {
        let score = want.score(count, sum);
        if count < want.min_count || want.min_score.is_some_and(|least| score < least) {
            return None;
        }
        total_score += score;
    }
    (total_score > 0.0).then_some(SeedScore {
        seed,
        total_score,
        hits,
    })
}

/// Higher score first, then more matches, then the lower seed.
pub(super) fn compare_scores(a: &SeedScore<'_>, b: &SeedScore<'_>) -> Ordering {
    b.total_score
        .total_cmp(&a.total_score)
        .then_with(|| b.hits.len().cmp(&a.hits.len()))
        .then_with(|| a.seed.cmp(&b.seed))
}
