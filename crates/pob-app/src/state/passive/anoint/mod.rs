//! Direct-notable anoint (`PoE` 1) and instill (`PoE` 2) impact ranking.
//!
//! Evaluates eligible passive tree notables directly without pathing by replacing the equipped
//! amulet's anoint (or attaching a blank amulet with only the candidate anoint when no amulet is
//! equipped) and ranking candidates by [`PowerStat`] delta.

mod types;

#[cfg(test)]
mod numeric_tests;
#[cfg(test)]
mod tests;

use std::collections::HashSet;
use std::sync::Arc;

use pob_core::Game;
use pob_core::build_xml::{BuildDocument, RawItem, TreeSpec};
use pob_data_gen::tree::{NodeKind, PassiveTreeData, TreeNode};

pub use types::{AnointRankEntry, AnointRankResult, AnointRankingBatch};
use types::{AnointRankSlots, anoint_deltas, matches_query, normalized_query, sort_entries};
pub(in crate::state) use types::{AnointRankingCache, AnointRankingCacheKey};

use super::node_power::types::{
    PowerStat, PowerValues, ResolvedBaselines, normalize_zero, read_resolved,
};
use super::spec_and_tree;
use crate::evaluate::{available_workers, evaluate_parallel, passive_tree_annotations};
use crate::state::items::{
    active_item_set_ref, assign_item_slot, item_craft_state, new_raw_item, next_item_id,
    rewrite_item_anoint,
};
use crate::{AppError, AppState, GameBundle, evaluate_build};

/// Equipment slot modified when ranking anoints.
const AMULET_SLOT: &str = "Amulet";

/// Placeholder notable name substituted once per candidate in the prepared amulet template.
const ANOINT_PLACEHOLDER: &str = "POBRS_ANOINT_PLACEHOLDER";

/// Most worker threads that one anoint ranking request uses.
pub(super) const MAX_ANOINT_WORKERS: usize = 16;

/// Worker threads that one anoint ranking request uses on this host: the hardware parallelism,
/// at most `MAX_ANOINT_WORKERS`.
#[must_use]
pub fn anoint_ranking_workers() -> usize {
    available_workers(MAX_ANOINT_WORKERS)
}

/// Copy of the active build and its game data for ranking anoints outside the state lock.
#[derive(Debug, Clone)]
pub struct AnointRankingSnapshot {
    doc: BuildDocument,
    bundle: Arc<GameBundle>,
    build_generation: u64,
    revision: u64,
    /// Zero-based number of the anoint that the candidates replace.
    anoint: usize,
}

/// Ranks eligible direct-notable anoints or instills for `snapshot` by `stat`.
///
/// Optional `query` applies a case-insensitive substring filter against notable name, stat lines,
/// and oil or emotion recipe names. Empty or whitespace-only queries match all eligible notables.
///
/// # Errors
///
/// Returns an error if the build has no passive spec, no free synthetic item ID exists when the
/// amulet slot is empty, or the baseline calculation fails.
pub fn rank_anoints(
    snapshot: &AnointRankingSnapshot,
    stat: PowerStat,
    query: Option<&str>,
) -> Result<AnointRankResult, AppError> {
    snapshot.compute(stat, query)
}

impl AppState {
    fn anoint_ranking_key(&self, anoint: usize) -> Result<AnointRankingCacheKey, AppError> {
        let doc = self.active_build_ref()?;
        let bundle = self
            .bundle(doc.game)
            .ok_or(AppError::BundleNotLoaded(doc.game))?;
        let (_, tree) = spec_and_tree(doc, bundle)?;
        Ok(AnointRankingCacheKey {
            build_generation: self.build_generation,
            revision: self.revision,
            tree_version: tree.tree_version.clone(),
            anoint,
        })
    }

    /// Copies the active build and its game data for [`rank_anoints`] and
    /// [`AnointRankingSnapshot::compute_batch`]. The candidates replace anoint number `anoint`
    /// (zero-based) of the amulet, as upstream `ItemsTabClass:anointItem`.
    ///
    /// # Errors
    ///
    /// Returns an error if no build is imported, its game data is not loaded, or it has no
    /// passive spec.
    pub fn anoint_ranking_snapshot(
        &self,
        anoint: usize,
    ) -> Result<AnointRankingSnapshot, AppError> {
        let doc = self.active_build_ref()?;
        let bundle = self
            .bundle_shared(doc.game)
            .ok_or(AppError::BundleNotLoaded(doc.game))?;
        let _ = spec_and_tree(doc, &bundle)?;
        Ok(AnointRankingSnapshot {
            doc: doc.clone(),
            bundle,
            build_generation: self.build_generation,
            revision: self.revision,
            anoint,
        })
    }

    /// Returns the cached anoint ranking of `stat` for anoint number `anoint` of the current build
    /// (filtered by `query`), or `None` on a miss.
    ///
    /// # Errors
    ///
    /// Returns an error if no build is imported, its game data is not loaded, or it has no
    /// passive spec.
    pub fn cached_anoint_ranking(
        &mut self,
        stat: PowerStat,
        anoint: usize,
        query: Option<&str>,
    ) -> Result<Option<AnointRankResult>, AppError> {
        let key = self.anoint_ranking_key(anoint)?;
        Ok(self
            .anoint_ranking_cache
            .get(&key, stat.index())
            .map(|result| result.filtered(query)))
    }

    /// Caches `batch`. A batch of an older build state is ignored.
    pub fn store_anoint_ranking(&mut self, batch: &AnointRankingBatch) {
        if self.is_current(batch.key.build_generation, batch.key.revision) {
            self.anoint_ranking_cache
                .put(batch.key.clone(), &batch.results);
        }
    }
}

/// How each worker applies a candidate notable onto its cloned [`BuildDocument`].
enum TargetMode {
    /// Substitutes [`ANOINT_PLACEHOLDER`] inside a prepared amulet item.
    Template {
        template_item: RawItem,
        item_index: usize,
        synthetic_slot: bool,
    },
    /// Fallback when the equipped amulet's raw text already contains [`ANOINT_PLACEHOLDER`].
    Rewrite {
        base_item: RawItem,
        item_index: usize,
    },
}

/// Prepared amulet target and exclusion state for one snapshot evaluation.
struct AnointTarget {
    current_anoint: Option<String>,
    other_anointed_ids: HashSet<u32>,
    mode: TargetMode,
}

/// Evaluated stats for one candidate notable.
struct CandidateRow<'a> {
    node: &'a TreeNode,
    after: PowerValues,
}

fn active_amulet_index(doc: &BuildDocument) -> Option<usize> {
    let set = active_item_set_ref(doc)?;
    let item_id = set
        .slots
        .iter()
        .find(|slot| slot.name == AMULET_SLOT && slot.item_id != 0)?
        .item_id;
    doc.items.iter().position(|item| item.id == item_id)
}

/// Passive node IDs currently active on the passive tree (main tree and active weapon set).
fn active_tree_nodes(doc: &BuildDocument, spec: &TreeSpec) -> HashSet<u32> {
    if doc.game == Game::Poe1 {
        return spec.nodes.iter().copied().collect();
    }
    let second = active_item_set_ref(doc).is_some_and(|set| set.use_second_weapon_set);
    let (active, other) = if second { (2, 1) } else { (1, 2) };
    let in_active: HashSet<u32> = spec
        .weapon_sets
        .get(&active)
        .into_iter()
        .flatten()
        .copied()
        .collect();
    let skipped: HashSet<u32> = spec
        .weapon_sets
        .get(&other)
        .into_iter()
        .flatten()
        .copied()
        .filter(|id| !in_active.contains(id))
        .collect();
    spec.nodes
        .iter()
        .copied()
        .filter(|id| !skipped.contains(id))
        .collect()
}

fn synthetic_amulet_text(game: Game) -> &'static str {
    match game {
        Game::Poe1 => concat!(
            "Rarity: NORMAL\nAnoint Preview\nImplicits: 1\n{crafted}Allocates ",
            "POBRS_ANOINT_PLACEHOLDER"
        ),
        Game::Poe2 => concat!(
            "Rarity: NORMAL\nAnoint Preview\nImplicits: 1\n{enchant}Allocates ",
            "POBRS_ANOINT_PLACEHOLDER"
        ),
    }
}

fn annotated_node_ids(doc: &BuildDocument, bundle: &GameBundle) -> Result<HashSet<u32>, AppError> {
    let annotations = passive_tree_annotations(doc, bundle)?;
    Ok(annotations
        .anointed_nodes
        .into_iter()
        .map(|node| node.node_id)
        .collect())
}

fn prepare_target(
    doc: &BuildDocument,
    bundle: &GameBundle,
    anoint: usize,
) -> Result<AnointTarget, AppError> {
    if let Some(item_index) = active_amulet_index(doc) {
        let raw = &doc.items[item_index];
        let current_anoint = item_craft_state(doc.game, raw)
            .anoints
            .into_iter()
            .nth(anoint);
        let stripped = rewrite_item_anoint(doc.game, raw, Some(&bundle.data), anoint, None);
        let mut stripped_doc = doc.clone();
        stripped_doc.items[item_index] = stripped;
        let other_anointed_ids = annotated_node_ids(&stripped_doc, bundle)?;
        let mode = if raw.text.contains(ANOINT_PLACEHOLDER) {
            TargetMode::Rewrite {
                base_item: raw.clone(),
                item_index,
            }
        } else {
            let template_item = rewrite_item_anoint(
                doc.game,
                raw,
                Some(&bundle.data),
                anoint,
                Some(ANOINT_PLACEHOLDER),
            );
            TargetMode::Template {
                template_item,
                item_index,
                synthetic_slot: false,
            }
        };
        return Ok(AnointTarget {
            current_anoint,
            other_anointed_ids,
            mode,
        });
    }

    let id = next_item_id(doc);
    if doc.items.iter().any(|item| item.id == id) {
        return Err(AppError::InvalidInput(
            "no free item ID after the last item".to_owned(),
        ));
    }
    let template_item = new_raw_item(id, synthetic_amulet_text(doc.game));
    Ok(AnointTarget {
        current_anoint: None,
        other_anointed_ids: annotated_node_ids(doc, bundle)?,
        mode: TargetMode::Template {
            template_item,
            item_index: doc.items.len(),
            synthetic_slot: true,
        },
    })
}

fn is_regular_notable(node: &TreeNode) -> bool {
    node.kind == NodeKind::Notable && node.ascendancy_name.is_none() && !node.name.trim().is_empty()
}

fn matches_eligibility(node: &TreeNode, has_recipes: bool, has_grouped: bool) -> bool {
    is_regular_notable(node)
        && (!has_recipes || !node.recipe.is_empty())
        && (!has_grouped || node.group_id.is_some())
}

/// Selects eligible direct-notable candidates from `tree`.
///
/// When the tree bundle has any regular notable with non-empty `recipe` metadata (standard
/// exported bundles), candidates are restricted to notables with a non-empty `recipe` (matching
/// upstream `NotableDBControl.lua`). When no notable in the tree has recipe metadata (legacy
/// bundles or synthetic test trees), all regular non-ascendancy notables are considered (excluding
/// ungrouped cluster-jewel notables if the tree has grouped notables).
fn eligible_notables<'a>(
    tree: &'a PassiveTreeData,
    excluded_ids: &HashSet<u32>,
    query: Option<&str>,
) -> (bool, Vec<&'a TreeNode>) {
    let has_recipes = tree
        .nodes
        .iter()
        .any(|node| is_regular_notable(node) && !node.recipe.is_empty());
    let has_grouped = !has_recipes
        && tree
            .nodes
            .iter()
            .any(|node| is_regular_notable(node) && node.group_id.is_some());
    let mut seen_names = HashSet::new();
    let candidates = tree
        .nodes
        .iter()
        .filter(|node| matches_eligibility(node, has_recipes, has_grouped))
        // Keep the first node per lowercase name, matching `Allocates <name>` resolution.
        .filter(|node| seen_names.insert(node.name.to_ascii_lowercase()))
        .filter(|node| !excluded_ids.contains(&node.id))
        .filter(|node| {
            query.is_none_or(|needle| matches_query(&node.name, &node.stats, &node.recipe, needle))
        })
        .collect();
    (has_recipes, candidates)
}

fn build_result(
    stat: PowerStat,
    before: Option<f64>,
    current_anoint: Option<String>,
    used_recipe_filter: bool,
    rows: &[CandidateRow<'_>],
) -> AnointRankResult {
    let Some(before) = before.filter(|value| value.is_finite()).map(normalize_zero) else {
        return AnointRankResult::empty(stat, current_anoint, used_recipe_filter);
    };
    let mut entries: Vec<AnointRankEntry> = rows
        .iter()
        .filter_map(|row| {
            let (delta, relative_delta) = anoint_deltas(before, row.after[stat.index()]?)?;
            Some(AnointRankEntry {
                node_id: row.node.id,
                name: row.node.name.clone(),
                stats: row.node.stats.clone(),
                recipe: row.node.recipe.clone(),
                delta,
                relative_delta,
            })
        })
        .collect();
    sort_entries(&mut entries);
    AnointRankResult {
        stat,
        baseline_value: before,
        current_anoint,
        used_recipe_filter,
        entries,
    }
}

impl AnointRankingSnapshot {
    fn spec_and_tree(&self) -> Result<(&TreeSpec, &PassiveTreeData), AppError> {
        spec_and_tree(&self.doc, &self.bundle)
    }

    fn excluded_ids(&self, spec: &TreeSpec, target: &AnointTarget) -> HashSet<u32> {
        let mut excluded = active_tree_nodes(&self.doc, spec);
        excluded.extend(&target.other_anointed_ids);
        excluded
    }

    /// Number of eligible notables that a ranking request with `query` evaluates.
    ///
    /// # Errors
    ///
    /// Returns an error if the build has no passive spec or no free synthetic item ID exists.
    pub fn candidate_count(&self, query: Option<&str>) -> Result<usize, AppError> {
        let (spec, tree) = self.spec_and_tree()?;
        let target = prepare_target(&self.doc, &self.bundle, self.anoint)?;
        let excluded = self.excluded_ids(spec, &target);
        let needle = normalized_query(query);
        let (_, candidates) = eligible_notables(tree, &excluded, needle.as_deref());
        Ok(candidates.len())
    }

    /// Ranks eligible direct-notable anoints or instills by `stat`, optionally filtered by
    /// `query`.
    ///
    /// # Errors
    ///
    /// Returns an error if the build has no passive spec, no free synthetic item ID exists, or
    /// the baseline calculation fails.
    pub fn compute(
        &self,
        stat: PowerStat,
        query: Option<&str>,
    ) -> Result<AnointRankResult, AppError> {
        self.compute_on(stat, query, anoint_ranking_workers())
    }

    /// Evaluates all eligible notables in one pass and returns results for all [`PowerStat`]
    /// metrics when `stat` has a finite baseline.
    ///
    /// # Errors
    ///
    /// Returns an error if the build has no passive spec, no free synthetic item ID exists, or
    /// the baseline calculation fails.
    pub fn compute_batch(&self, stat: PowerStat) -> Result<AnointRankingBatch, AppError> {
        self.compute_batch_on(stat, anoint_ranking_workers())
    }

    pub(super) fn compute_on(
        &self,
        stat: PowerStat,
        query: Option<&str>,
        workers: usize,
    ) -> Result<AnointRankResult, AppError> {
        let Some(needle) = normalized_query(query) else {
            return Ok(self.compute_batch_on(stat, workers)?.into_result(stat));
        };
        let (spec, tree) = self.spec_and_tree()?;
        let target = prepare_target(&self.doc, &self.bundle, self.anoint)?;
        let excluded = self.excluded_ids(spec, &target);
        let (used_recipe_filter, candidates) = eligible_notables(tree, &excluded, Some(&needle));
        let baseline = evaluate_build(&self.doc, &self.bundle)?;
        let mut baselines: ResolvedBaselines = [None; PowerStat::ALL.len()];
        baselines[stat.index()] = stat.resolve(&baseline);
        let Some((_, before)) = baselines[stat.index()] else {
            return Ok(AnointRankResult::empty(
                stat,
                target.current_anoint,
                used_recipe_filter,
            ));
        };
        let rows = self.evaluate_rows(&target, &candidates, &baselines, workers);
        Ok(build_result(
            stat,
            Some(before),
            target.current_anoint,
            used_recipe_filter,
            &rows,
        ))
    }

    pub(super) fn compute_batch_on(
        &self,
        stat: PowerStat,
        workers: usize,
    ) -> Result<AnointRankingBatch, AppError> {
        let (spec, tree) = self.spec_and_tree()?;
        let key = AnointRankingCacheKey {
            build_generation: self.build_generation,
            revision: self.revision,
            tree_version: tree.tree_version.clone(),
            anoint: self.anoint,
        };
        let target = prepare_target(&self.doc, &self.bundle, self.anoint)?;
        let excluded = self.excluded_ids(spec, &target);
        let (used_recipe_filter, candidates) = eligible_notables(tree, &excluded, None);
        let baseline = evaluate_build(&self.doc, &self.bundle)?;
        let baselines = PowerStat::resolve_all(&baseline);
        let mut results = AnointRankSlots::default();
        if baselines[stat.index()].is_none() {
            results[stat.index()] = Some(AnointRankResult::empty(
                stat,
                target.current_anoint.clone(),
                used_recipe_filter,
            ));
            return Ok(AnointRankingBatch {
                key,
                current_anoint: target.current_anoint,
                used_recipe_filter,
                results,
            });
        }
        let rows = self.evaluate_rows(&target, &candidates, &baselines, workers);
        for (slot, (each, resolved)) in results
            .iter_mut()
            .zip(PowerStat::ALL.into_iter().zip(baselines))
        {
            *slot = Some(build_result(
                each,
                resolved.map(|(_, value)| value),
                target.current_anoint.clone(),
                used_recipe_filter,
                &rows,
            ));
        }
        Ok(AnointRankingBatch {
            key,
            current_anoint: target.current_anoint,
            used_recipe_filter,
            results,
        })
    }

    fn init_worker_doc(&self, target: &AnointTarget) -> BuildDocument {
        let mut doc = self.doc.clone();
        match &target.mode {
            TargetMode::Template {
                template_item,
                item_index,
                synthetic_slot: true,
            } => {
                doc.items.push(template_item.clone());
                assign_item_slot(&mut doc, AMULET_SLOT, template_item.id);
                debug_assert_eq!(doc.items.len().saturating_sub(1), *item_index);
            }
            TargetMode::Template {
                template_item,
                item_index,
                synthetic_slot: false,
            } => {
                doc.items[*item_index] = template_item.clone();
            }
            TargetMode::Rewrite { .. } => {}
        }
        doc
    }

    fn evaluate_rows<'a>(
        &self,
        target: &AnointTarget,
        candidates: &[&'a TreeNode],
        baselines: &ResolvedBaselines,
        workers: usize,
    ) -> Vec<CandidateRow<'a>> {
        evaluate_parallel(
            candidates,
            workers,
            || self.init_worker_doc(target),
            |doc, &node| self.evaluate_candidate(doc, target, node, baselines),
        )
    }

    fn evaluate_candidate<'a>(
        &self,
        doc: &mut BuildDocument,
        target: &AnointTarget,
        node: &'a TreeNode,
        baselines: &ResolvedBaselines,
    ) -> Option<CandidateRow<'a>> {
        match &target.mode {
            TargetMode::Template {
                template_item,
                item_index,
                ..
            } => {
                doc.items[*item_index].text =
                    template_item
                        .text
                        .replacen(ANOINT_PLACEHOLDER, &node.name, 1);
            }
            TargetMode::Rewrite {
                base_item,
                item_index,
            } => {
                doc.items[*item_index] = rewrite_item_anoint(
                    doc.game,
                    base_item,
                    Some(&self.bundle.data),
                    self.anoint,
                    Some(&node.name),
                );
            }
        }
        let after = evaluate_build(doc, &self.bundle).ok()?;
        Some(CandidateRow {
            node,
            after: read_resolved(&after, baselines),
        })
    }
}
