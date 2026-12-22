//! The weights of a weighted trade search: the calculation tests each mod that can roll on an
//! item of the slot (`TradeQueryGenerator:StartQuery`, `ExecuteQuery`, and `GenerateModWeights`).

use std::collections::HashSet;
use std::sync::Arc;

use pob_core::Game;
use pob_core::build_xml::{BuildDocument, RawItem};
use pob_poe1::item::ParsedItem;
use serde_json::Value;

use super::category::{TradeCategory, TradeJewelType, trade_category};
use super::data::{QueryMod, TradeData};
use super::options::{EldritchMods, TradeModGroup, TradeModsMode, TradeQueryOptions};
use super::query::{QueryKind, QueryTarget, TradeModWeight, build_query};
use super::slot::{TradeSlot, TradeTarget, evaluate_in_slot};
use super::stat_weights::weighted_ratio;
use super::test_item::{TestBase, test_line, tested_value};
use super::unique::{TradePlace, TradeUnique, added_notable, evaluate_with_nodes};
use crate::build_state::items::craft::identity::{raw_base_name, resolve_base};
use crate::build_state::items::{ItemReader, active_item_set_ref, new_raw_item, next_item_id};
use crate::build_state::passive::spec_and_tree;
use crate::evaluate::{available_workers, evaluate_parallel};
use crate::{
    BuildError, BuildState, CancelToken, GameData, UnifiedCalcOutput, active_spec, evaluate_build,
};

const MAX_WORKERS: usize = 16;
/// The smallest change of the weighted stats, times 1000, that gives a mod a weight.
const MIN_STAT_DIFF: f64 = 0.01;

/// A weighted trade search.
#[derive(Debug, Clone, PartialEq)]
pub struct TradeQuery {
    /// The query of the trade site: the `query` member of a search.
    pub query: Value,
    /// The weight of each trade stat that raises the weighted stats, best first.
    pub weights: Vec<TradeModWeight>,
    /// The lowest weighted sum: half of the change that the mods of the item in the slot give.
    pub min_weight: f64,
}

/// Copy of the build and its data for the weights of a trade search outside the build state lock.
#[derive(Debug, Clone)]
pub struct TradeQuerySnapshot {
    doc: BuildDocument,
    game_data: Arc<GameData>,
    trade: Arc<TradeData>,
    target: TradeTarget,
    options: TradeQueryOptions,
}

/// The weights of the tested mods, and the weighted value of the build without them.
struct ModWeights {
    weights: Vec<TradeModWeight>,
    baseline: UnifiedCalcOutput,
    base_value: f64,
}

impl BuildState {
    /// Copies the build and its game data to make a weighted trade search for `target`.
    ///
    /// # Errors
    ///
    /// Returns an error if no build is active, its game data is not loaded, or `trade` is the
    /// data of another game.
    pub fn trade_query_snapshot(
        &self,
        trade: Arc<TradeData>,
        target: TradeTarget,
        options: TradeQueryOptions,
    ) -> Result<TradeQuerySnapshot, BuildError> {
        let doc = self.active_build_ref()?.clone();
        let game_data = self
            .game_data_shared(doc.game)
            .ok_or(BuildError::GameDataNotLoaded(doc.game))?;
        if trade.game != doc.game {
            return Err(BuildError::GameMismatch {
                build: doc.game,
                data_game: trade.game,
            });
        }
        Ok(TradeQuerySnapshot {
            doc,
            game_data,
            trade,
            target,
            options,
        })
    }
}

/// The mod groups of `QueryMods.lua` that a search weighs, in order.
fn mod_groups(game: Game, options: &TradeQueryOptions) -> Vec<&'static str> {
    let has = |group| options.extra_mods.contains(&group);
    let keeps_added = options.result_mods.added == TradeModsMode::Keep;
    let mut groups = vec!["Explicit", "Implicit"];
    if has(TradeModGroup::Corrupted) {
        groups.push("Corrupted");
    }
    match game {
        Game::Poe1 => {
            if has(TradeModGroup::Talisman) {
                groups.push("Enchant");
            }
            if has(TradeModGroup::Scourge) {
                groups.push("Scourge");
            }
            if keeps_added {
                groups.extend(["Eater", "Exarch"]);
            }
        }
        Game::Poe2 => {
            if keeps_added {
                groups.push("Rune");
            }
        }
    }
    groups
}

/// An eldritch implicit that needs a pinnacle or a unique boss.
fn is_presence_mod(group: &str, key: &str) -> bool {
    matches!(group, "Eater" | "Exarch")
        && (key.ends_with("PinnaclePresence") || key.ends_with("UniquePresence"))
}

/// The lines of `text` at `sources`, in order.
fn lines_at(text: &str, sources: impl Iterator<Item = Option<usize>>) -> Vec<String> {
    let lines: Vec<&str> = text.lines().collect();
    sources
        .filter_map(|source| lines.get(source?))
        .map(|line| (*line).to_owned())
        .collect()
}

impl TradeQuerySnapshot {
    fn game(&self) -> Game {
        self.doc.game
    }

    /// The item in `slot`.
    fn current_item(&self, slot: &TradeSlot) -> Option<&RawItem> {
        let id = match slot {
            TradeSlot::Slot(name) => active_item_set_ref(&self.doc)?
                .slots
                .iter()
                .find(|slot| slot.name == *name)
                .map(|slot| slot.item_id),
            TradeSlot::Socket(node) => active_spec(&self.doc)?.sockets.get(node).copied(),
        }?;
        self.doc.items.iter().find(|item| item.id == id)
    }

    /// The category of a search for `slot`, from the slot and the base of its item.
    fn category(
        &self,
        slot: &TradeSlot,
        current: Option<&RawItem>,
    ) -> Result<TradeCategory, BuildError> {
        let data = &self.game_data.data;
        let base = current.and_then(|item| resolve_base(&raw_base_name(&item.text), data));
        let slot = match slot {
            TradeSlot::Slot(name) => Some(name.as_str()),
            TradeSlot::Socket(_) => None,
        };
        let item = base.map(|base| (base.item_type.as_str(), base.sub_type.as_deref()));
        trade_category(self.game(), slot, item, self.options.jewel_type).ok_or_else(|| {
            BuildError::InvalidInput(format!(
                "trade search isn't supported for {}",
                slot.map_or_else(|| "this jewel type".to_owned(), str::to_owned)
            ))
        })
    }

    /// The build with the item `text` in `slot`.
    fn evaluate_with(&self, slot: &TradeSlot, text: &str) -> Result<UnifiedCalcOutput, BuildError> {
        let item = new_raw_item(next_item_id(&self.doc), text);
        evaluate_in_slot(&self.doc, &self.game_data, slot, &item)
    }

    /// The query mods of `groups` that the search tests, each with its range in `category`. A
    /// trade stat that two groups have is tested once, with the range of the first group.
    fn candidates(&self, groups: &[&str], category: &str) -> Vec<(&QueryMod, [f64; 2])> {
        let mut seen = HashSet::new();
        let mut candidates = Vec::new();
        for &group in groups {
            for (key, query_mod) in self.trade.group(group) {
                if self.options.eldritch == EldritchMods::Regular && is_presence_mod(group, key) {
                    continue;
                }
                let Some(&range) = query_mod.ranges.get(category) else {
                    continue;
                };
                if seen.insert(query_mod.trade_id.as_str()) {
                    candidates.push((query_mod, range));
                }
            }
        }
        candidates
    }

    /// The implicit and explicit lines of the item in the slot, without enchantments
    /// (`FinishQuery`).
    fn current_mod_lines(&self, item: &RawItem) -> Vec<String> {
        let data = &self.game_data.data;
        match &self.game_data.mod_parser {
            crate::GameModParser::Poe1(parser) => {
                let reader = ItemReader::new(Game::Poe1, Some(&self.game_data));
                let parsed = ParsedItem::from_raw_item(item, reader.poe1_options(), parser);
                let lines = [
                    &parsed.explicit_mods,
                    &parsed.scourge_mods,
                    &parsed.implicit_mods,
                    &parsed.crucible_mods,
                ];
                let sources = lines.into_iter().flatten().map(|line| line.source);
                lines_at(&item.text, sources)
            }
            crate::GameModParser::Poe2(parser) => {
                let parsed = pob_poe2::item::parse_item_with_data(&item.text, data, parser);
                let lines = [&parsed.explicit_lines, &parsed.implicit_lines];
                let sources = lines.into_iter().flatten().map(|line| line.source);
                lines_at(&item.text, sources)
            }
        }
    }

    /// Tests each mod and returns the weighted search (`FinishQuery`).
    ///
    /// # Errors
    ///
    /// Returns [`BuildError::InvalidInput`] if the trade search does not support the slot, a
    /// unique item has no place in the build, or no mod raises the weighted stats, the error of a
    /// calculation, or [`BuildError::Canceled`] when `cancel` is canceled.
    pub fn compute(&self, cancel: &CancelToken) -> Result<TradeQuery, BuildError> {
        match &self.target {
            TradeTarget::Slot(slot) => self.compute_slot(slot, cancel),
            TradeTarget::Unique(unique) => match unique.place(&self.doc, &self.game_data)? {
                TradePlace::Nodes => self.compute_nodes(*unique, cancel),
                TradePlace::Slot(slot) => self.compute_unique(*unique, &slot, cancel),
            },
        }
    }

    fn compute_slot(
        &self,
        slot: &TradeSlot,
        cancel: &CancelToken,
    ) -> Result<TradeQuery, BuildError> {
        let game = self.game();
        let current = self.current_item(slot);
        let category = self.category(slot, current)?;
        let current_base = current.map(|item| {
            let name = raw_base_name(&item.text);
            resolve_base(&name, &self.game_data.data).map_or(name, |base| base.name.clone())
        });
        let radius = game == Game::Poe2 && self.options.jewel_type == TradeJewelType::Radius;
        let base = TestBase::of(game, current_base.as_deref(), radius);
        let groups = mod_groups(game, &self.options);
        let candidates = self.candidates(&groups, category.ranges);
        let tested = self.weigh_mods(slot, &base, &candidates, cancel)?;
        let kind = QueryKind::Category(category.query);
        self.finish(slot, &base, tested, kind)
    }

    fn compute_unique(
        &self,
        unique: TradeUnique,
        slot: &TradeSlot,
        cancel: &CancelToken,
    ) -> Result<TradeQuery, BuildError> {
        let game = self.game();
        let (name, radius) = unique.test_base(game);
        let base = TestBase {
            name: name.to_owned(),
            radius,
        };
        let mut groups = vec![unique.mod_group(game)];
        if unique == TradeUnique::WatchersEye
            && self.options.extra_mods.contains(&TradeModGroup::Corrupted)
        {
            groups.push("Corrupted");
        }
        let candidates = self.candidates(&groups, unique.ranges());
        let tested = self.weigh_mods(slot, &base, &candidates, cancel)?;
        self.finish(slot, &base, tested, unique_kind(unique, game))
    }

    /// Tests each mod of `candidates` on an item of `base` in `slot`.
    fn weigh_mods(
        &self,
        slot: &TradeSlot,
        base: &TestBase,
        candidates: &[(&QueryMod, [f64; 2])],
        cancel: &CancelToken,
    ) -> Result<ModWeights, BuildError> {
        let game = self.game();
        let weights = &self.options.stat_weights;
        let max_increase = self.game_data.constants.max_stat_increase();
        cancel.check()?;
        let baseline = evaluate_build(&self.doc, &self.game_data)?;
        let empty = self.evaluate_with(slot, &base.item_text([]))?;
        // The change of an item of the base without mods, which each mod weight leaves out.
        let base_value = weighted_ratio(&baseline, &empty, weights, max_increase) * 1000.0;
        let mod_weights = evaluate_parallel(
            candidates,
            available_workers(MAX_WORKERS),
            || (),
            |(), (query_mod, range)| {
                let value = tested_value(*range);
                if cancel.is_canceled() || value == 0.0 {
                    return None;
                }
                let line = test_line(game, query_mod, *range);
                let output = self
                    .evaluate_with(slot, &base.item_text([line.as_str()]))
                    .ok()?;
                let diff =
                    weighted_ratio(&baseline, &output, weights, max_increase) * 1000.0 - base_value;
                (diff > MIN_STAT_DIFF).then(|| TradeModWeight {
                    trade_id: query_mod.trade_id.clone(),
                    weight: diff / value,
                    mean_stat_diff: diff,
                    invert: game == Game::Poe1 && query_mod.sign.as_deref() == Some("-"),
                })
            },
        );
        cancel.check()?;
        Ok(ModWeights {
            weights: sorted(mod_weights),
            baseline,
            base_value,
        })
    }

    /// The search with the minimum weight from the mods of the item in `slot`.
    fn finish(
        &self,
        slot: &TradeSlot,
        base: &TestBase,
        tested: ModWeights,
        kind: QueryKind<'_>,
    ) -> Result<TradeQuery, BuildError> {
        let weights = &self.options.stat_weights;
        let max_increase = self.game_data.constants.max_stat_increase();
        let current_output = match self.current_item(slot) {
            Some(item) => {
                let lines = self.current_mod_lines(item);
                self.evaluate_with(slot, &base.item_text(lines.iter().map(String::as_str)))?
            }
            None => tested.baseline.clone(),
        };
        let current_diff = weighted_ratio(&tested.baseline, &current_output, weights, max_increase)
            * 1000.0
            - tested.base_value;
        // All mods at once multiply each other, so half of the change of the current mods
        // starts the search at small upgrades.
        let min_weight = current_diff * 0.5;
        self.query(kind, min_weight, tested.weights)
    }

    /// Weighs each notable that a Megalomaniac can add by the change of allocating it.
    fn compute_nodes(
        &self,
        unique: TradeUnique,
        cancel: &CancelToken,
    ) -> Result<TradeQuery, BuildError> {
        let game = self.game();
        let weights = &self.options.stat_weights;
        let max_increase = self.game_data.constants.max_stat_increase();
        let (_, tree) = spec_and_tree(&self.doc, &self.game_data)?;
        cancel.check()?;
        let baseline = evaluate_build(&self.doc, &self.game_data)?;
        let base_value = weighted_ratio(&baseline, &baseline, weights, max_increase) * 1000.0;
        let mut seen = HashSet::new();
        let nodes: Vec<(&str, u32)> = self
            .trade
            .group(unique.mod_group(game))
            .filter_map(|(_, query_mod)| {
                let node = added_notable(game, tree, &query_mod.text)?;
                seen.insert(query_mod.trade_id.as_str())
                    .then_some((query_mod.trade_id.as_str(), node.id))
            })
            .collect();
        let node_weights = evaluate_parallel(
            &nodes,
            available_workers(MAX_WORKERS),
            || (),
            |(), (trade_id, node)| {
                if cancel.is_canceled() {
                    return None;
                }
                let output = evaluate_with_nodes(&self.doc, &self.game_data, &[*node]).ok()?;
                let diff =
                    weighted_ratio(&baseline, &output, weights, max_increase) * 1000.0 - base_value;
                (diff > MIN_STAT_DIFF).then(|| TradeModWeight {
                    trade_id: (*trade_id).to_owned(),
                    weight: diff,
                    mean_stat_diff: diff,
                    invert: false,
                })
            },
        );
        cancel.check()?;
        let node_weights = sorted(node_weights);
        // Nothing to compare with: three times the weight of the weakest notable.
        let min_weight = node_weights
            .last()
            .map_or(0.0, |weakest| weakest.weight * 3.0);
        self.query(unique_kind(unique, game), min_weight, node_weights)
    }

    fn query(
        &self,
        kind: QueryKind<'_>,
        min_weight: f64,
        weights: Vec<TradeModWeight>,
    ) -> Result<TradeQuery, BuildError> {
        let target = QueryTarget {
            kind,
            min_weight,
            weights: &weights,
        };
        let query = build_query(self.game(), &target, &self.options)?;
        Ok(TradeQuery {
            query,
            weights,
            min_weight,
        })
    }
}

/// The query of a unique item: its name, its base, and its category.
fn unique_kind(unique: TradeUnique, game: Game) -> QueryKind<'static> {
    QueryKind::Unique {
        name: unique.name(),
        base_type: unique.base_type(game),
        category: unique.category(),
    }
}

/// `weights` with the stats that change the weighted stats most first.
fn sorted(mut weights: Vec<TradeModWeight>) -> Vec<TradeModWeight> {
    weights.sort_by(|a, b| {
        b.mean_stat_diff
            .total_cmp(&a.mean_stat_diff)
            .then_with(|| b.weight.abs().total_cmp(&a.weight.abs()))
            .then_with(|| a.trade_id.cmp(&b.trade_id))
    });
    weights
}
