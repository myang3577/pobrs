//! Stat changes of an item in each place that it fits (`ItemsTabClass:AddItemStatDifferences`).

use std::cmp::Reverse;
use std::collections::BTreeSet;
use std::sync::Arc;

use pob_core::Game;
use pob_core::build_xml::{BuildDocument, RawItem};
use pob_data_gen::game_data::BaseItemDef;
use pob_data_gen::tree::NodeKind;
use serde::{Deserialize, Serialize};

use super::slots::{accepted_slots, equip_slots, fits_main_hand};
use crate::evaluate::{available_workers, evaluate_parallel, stat_deltas};
use crate::state::AppState;
use crate::state::edit::{active_spec_mut, not_found};
use crate::state::items::craft::identity::{raw_base_name, resolve_base, resolve_item_type};
use crate::state::items::craft::validate_cluster_destination_socket;
use crate::state::items::{
    ItemReader, active_item_set_mut, active_item_set_ref, assign_item_slot, new_raw_item,
    next_item_id,
};
use crate::{AppError, GameBundle, StatDelta, UnifiedCalcOutput, active_spec, evaluate_build};

const MAX_WORKERS: usize = 8;
/// Number of a flask or charm slot that a build does not have. It holds an item that the build
/// has no free slot for.
const EXTRA_SLOT: u32 = 9;

/// The item of a comparison.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ComparedItem {
    /// An item of the build, by ID.
    Id(u32),
    /// The text of an item that is not in the build.
    Text(String),
}

/// What the player does with the item.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum ItemChange {
    /// Puts the item in a slot.
    Equip,
    /// Takes the item out of its slot.
    Remove,
    /// Turns on a flask, charm, or tincture.
    Activate,
    /// Turns off a flask, charm, or tincture.
    Deactivate,
}

/// Stat changes of one change of an item.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ItemComparison {
    /// What the player does with the item.
    pub change: ItemChange,
    /// Name of the equipment slot or of the jewel socket.
    pub slot: String,
    /// Name of the item that leaves the slot.
    pub replaced: Option<String>,
    /// Non-zero changes across key headline stats.
    pub deltas: Vec<StatDelta>,
}

/// Copy of the build and its game data for a comparison outside the app state lock.
#[derive(Debug, Clone)]
pub struct ItemComparisonSnapshot {
    /// The build, with the item.
    doc: BuildDocument,
    bundle: Arc<GameBundle>,
    item_id: u32,
    slot: Option<String>,
}

/// Where a change puts the item.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Place {
    /// An equipment slot or a jewel socket of equipment.
    Slot(String),
    /// A jewel socket of the passive tree.
    Socket(u32),
}

/// A change that a comparison calculates.
#[derive(Debug, Clone)]
pub(in crate::state::items) struct Candidate {
    change: ItemChange,
    place: Place,
    label: String,
    /// ID of the item in the place.
    current: Option<u32>,
}

impl AppState {
    /// Copies the build and its game data to compare `item` in each place that it fits, or only
    /// in `slot`.
    ///
    /// # Errors
    ///
    /// Returns an error if the build, its game data, or the item is missing.
    pub fn item_comparison_snapshot(
        &self,
        item: &ComparedItem,
        slot: Option<&str>,
    ) -> Result<ItemComparisonSnapshot, AppError> {
        let doc = self.active_build_ref()?.clone();
        let bundle = self
            .bundle_shared(doc.game)
            .ok_or(AppError::BundleNotLoaded(doc.game))?;
        let slot = slot.map(str::to_owned);
        match item {
            ComparedItem::Id(id) if doc.items.iter().any(|item| item.id == *id) => {
                Ok(ItemComparisonSnapshot {
                    doc,
                    bundle,
                    item_id: *id,
                    slot,
                })
            }
            ComparedItem::Id(id) => Err(not_found(format_args!("item {id}"))),
            ComparedItem::Text(text) => {
                Ok(ItemComparisonSnapshot::of_text(doc, bundle, text, slot))
            }
        }
    }
}

impl ItemComparisonSnapshot {
    /// A comparison of the item `text`, which the build does not have.
    pub(in crate::state::items) fn of_text(
        mut doc: BuildDocument,
        bundle: Arc<GameBundle>,
        text: &str,
        slot: Option<String>,
    ) -> Self {
        let item_id = next_item_id(&doc);
        doc.items.push(new_raw_item(item_id, text));
        Self {
            doc,
            bundle,
            item_id,
            slot,
        }
    }

    /// Calculates the build after a change of the item.
    pub(in crate::state::items) fn evaluate(
        &self,
        candidate: &Candidate,
    ) -> Option<UnifiedCalcOutput> {
        let mut doc = self.doc.clone();
        candidate.apply(&mut doc, self.item_id);
        evaluate_build(&doc, &self.bundle).ok()
    }

    /// Calculates the stat changes, with the most useful place first.
    ///
    /// # Errors
    ///
    /// Returns an error if the calculation of the build fails.
    pub fn compute(&self) -> Result<Vec<ItemComparison>, AppError> {
        let baseline = evaluate_build(&self.doc, &self.bundle)?;
        let candidates = self.limited_unique_places(self.candidates(&baseline));
        let mut results = evaluate_parallel(
            &candidates,
            available_workers(MAX_WORKERS),
            || (),
            |(), candidate| Some((candidate, self.evaluate(candidate)?)),
        );
        results.sort_by(|(a, out_a), (b, out_b)| {
            let rank = |candidate: &Candidate| {
                (
                    Reverse(candidate.current.is_none()),
                    Reverse(self.is_similar(candidate.current)),
                )
            };
            let stats = |output: &UnifiedCalcOutput| {
                ["FullDPS", "CombinedDPS", "TotalEHP"].map(|key| output.stat(key).unwrap_or(0.0))
            };
            let by_stats = stats(out_b)
                .into_iter()
                .zip(stats(out_a))
                .map(|(b, a)| b.total_cmp(&a))
                .find(|order| order.is_ne());
            rank(a)
                .cmp(&rank(b))
                .then(by_stats.unwrap_or(std::cmp::Ordering::Equal))
                .then_with(|| a.label.cmp(&b.label))
        });
        Ok(results
            .into_iter()
            .map(|(candidate, output)| ItemComparison {
                change: candidate.change,
                slot: candidate.label.clone(),
                replaced: self.replaced_name(candidate),
                deltas: stat_deltas(&self.bundle.display, &baseline, &output),
            })
            .collect())
    }

    fn item(&self, id: u32) -> Option<&RawItem> {
        self.doc.items.iter().find(|item| item.id == id)
    }

    fn text(&self) -> &str {
        self.item(self.item_id).map_or("", |item| &item.text)
    }

    fn base_of(&self, text: &str) -> Option<&BaseItemDef> {
        resolve_base(&raw_base_name(text), &self.bundle.data)
    }

    pub(in crate::state::items) fn candidates(
        &self,
        baseline: &UnifiedCalcOutput,
    ) -> Vec<Candidate> {
        let text = self.text();
        let data = Some(&self.bundle.data);
        let kind = resolve_item_type(self.doc.game, &raw_base_name(text), None, text, data);
        if matches!(kind.as_deref(), Some("Flask" | "Charm" | "Tincture")) {
            return vec![self.toggle(kind.as_deref() == Some("Charm"))];
        }
        let mut places: Vec<_> = self
            .usable_slots(baseline)
            .into_iter()
            .map(|slot| (slot.clone(), Place::Slot(slot)))
            .collect();
        if kind.as_deref() == Some("Jewel") {
            places.extend(self.tree_sockets());
        }
        places
            .into_iter()
            .filter(|(label, _)| self.slot.as_ref().is_none_or(|slot| slot == label))
            .map(|(label, place)| self.equip_or_remove(label, place))
            .collect()
    }

    fn equip_or_remove(&self, label: String, place: Place) -> Candidate {
        let current = match &place {
            Place::Slot(name) => active_item_set_ref(&self.doc).and_then(|set| {
                let slot = set.slots.iter().find(|slot| slot.name == *name)?;
                Some(slot.item_id)
            }),
            Place::Socket(node) => {
                active_spec(&self.doc).and_then(|spec| spec.sockets.get(node).copied())
            }
        }
        .filter(|id| self.item(*id).is_some());
        Candidate {
            change: if current == Some(self.item_id) {
                ItemChange::Remove
            } else {
                ItemChange::Equip
            },
            place,
            label,
            current,
        }
    }

    /// Turns the flask, charm, or tincture on or off.
    fn toggle(&self, is_charm: bool) -> Candidate {
        let prefix = if is_charm { "Charm " } else { "Flask " };
        let slots = active_item_set_ref(&self.doc).map_or(&[][..], |set| &set.slots);
        let worn = slots
            .iter()
            .find(|slot| slot.item_id == self.item_id && slot.name.starts_with(prefix));
        let name = worn.map_or_else(|| format!("{prefix}{EXTRA_SLOT}"), |slot| slot.name.clone());
        Candidate {
            change: if worn.is_some_and(|slot| slot.active) {
                ItemChange::Deactivate
            } else {
                ItemChange::Activate
            },
            label: worn.map_or_else(String::new, |slot| slot.name.clone()),
            place: Place::Slot(name),
            current: None,
        }
    }

    /// Equipment slots of the active weapon set that the build can use and that accept the item.
    fn usable_slots(&self, baseline: &UnifiedCalcOutput) -> Vec<String> {
        let Some(item) = self.item(self.item_id) else {
            return Vec::new();
        };
        let has_ring = baseline.flags.get("AdditionalRingSlot") == Some(&true);
        let version = active_spec(&self.doc).and_then(|spec| spec.tree_version.as_deref());
        let tree = version.unwrap_or(&self.bundle.tree.tree_version);
        let set = active_item_set_ref(&self.doc);
        let second_set = set.is_some_and(|set| set.use_second_weapon_set);
        let usable = |slot: &str| match slot {
            "Ring 3" => has_ring,
            "Graft 1" | "Graft 2" => tree.contains("3_27"),
            "Head" | "Body" | "Arm" | "Leg" => tree.contains("3_30"),
            _ => !slot.starts_with("Weapon ") || slot.ends_with(" Swap") == second_set,
        };
        let mut candidates: Vec<String> = equip_slots(self.doc.game)
            .iter()
            .filter(|slot| usable(slot))
            .map(|slot| (*slot).to_owned())
            .collect();
        let sockets: Vec<_> = candidates
            .iter()
            .flat_map(|slot| self.jewel_sockets_of(slot))
            .collect();
        candidates.extend(sockets);
        let accepted = accepted_slots(
            self.doc.game,
            item,
            Some(&self.bundle.data),
            candidates.iter().map(String::as_str),
        );
        accepted
            .into_iter()
            .filter(|slot| self.fits_beside_main_hand(slot))
            .filter(|slot| !slot.contains(" Jewel Socket ") || !is_unique(&item.text))
            .map(str::to_owned)
            .collect()
    }

    /// Names of the jewel sockets of the item in `slot`.
    fn jewel_sockets_of(&self, slot: &str) -> Vec<String> {
        let kind = match self.doc.game {
            Game::Poe1 => "Abyssal",
            Game::Poe2 => "Jewel",
        };
        let reader = ItemReader::new(self.doc.game, Some(&self.bundle.data));
        let sockets = self
            .item_in(slot)
            .and_then(|item| reader.card(item, &self.bundle.constants, self.doc.meta.level))
            .map_or(0, |card| card.jewel_sockets);
        (1..=sockets)
            .map(|number| format!("{slot} {kind} Socket {number}"))
            .collect()
    }

    fn item_in(&self, slot: &str) -> Option<&RawItem> {
        let set = active_item_set_ref(&self.doc)?;
        let id = set.slots.iter().find(|entry| entry.name == slot)?.item_id;
        self.item(id)
    }

    /// Whether the weapon in the main hand allows the item in an off-hand slot.
    fn fits_beside_main_hand(&self, slot: &str) -> bool {
        let Some(main_slot) = slot
            .strip_prefix("Weapon 2")
            .filter(|rest| rest.is_empty() || *rest == " Swap")
            .map(|rest| format!("Weapon 1{rest}"))
        else {
            return true;
        };
        let main = self
            .item_in(&main_slot)
            .and_then(|item| self.base_of(&item.text));
        let Some(off) = self.base_of(self.text()) else {
            return true;
        };
        let main = main.map(|base| base.item_type.as_str());
        fits_main_hand(self.doc.game, main, &off.item_type)
    }

    /// Jewel sockets of the passive tree that the jewel fits, with the number that upstream shows.
    fn tree_sockets(&self) -> Vec<(String, Place)> {
        let (Some(spec), Some(base)) = (active_spec(&self.doc), self.base_of(self.text())) else {
            return Vec::new();
        };
        let Ok(tree) = self.bundle.tree_for_version(spec.tree_version.as_deref()) else {
            return Vec::new();
        };
        let is_socket = |id: u32| {
            tree.node(id)
                .is_some_and(|node| node.kind == NodeKind::JewelSocket)
        };
        let ids: BTreeSet<u32> = spec
            .nodes
            .iter()
            .copied()
            .filter(|id| is_socket(*id) || spec.sockets.contains_key(id))
            .collect();
        let cluster = self
            .bundle
            .data
            .cluster_jewels
            .iter()
            .find(|jewel| jewel.base_name == base.name);
        (1..)
            .zip(ids)
            .filter(|(_, node)| {
                cluster.is_none_or(|jewel| {
                    validate_cluster_destination_socket(&self.doc, Some(tree), *node, jewel).is_ok()
                })
            })
            .map(|(number, node)| (format!("Jewel Socket #{number}"), Place::Socket(node)))
            .collect()
    }

    /// Keeps only the places of the same unique when the build cannot hold another one.
    fn limited_unique_places(&self, candidates: Vec<Candidate>) -> Vec<Candidate> {
        let limit = self.text().lines().find_map(|line| {
            let rest = line.trim().strip_prefix("Limited to:")?;
            rest.split_whitespace().next()?.parse::<usize>().ok()
        });
        let is_same = |candidate: &Candidate| {
            candidate
                .current
                .is_some_and(|id| self.is_same_unique(self.item(id)))
        };
        let count = candidates.iter().filter(|entry| is_same(entry)).count();
        if limit != Some(count) {
            return candidates;
        }
        candidates
            .into_iter()
            .filter(|entry| is_same(entry))
            .collect()
    }

    fn is_same_unique(&self, other: Option<&RawItem>) -> bool {
        let text = self.text();
        is_unique(text) && other.is_some_and(|other| item_name(&other.text) == item_name(text))
    }

    /// Whether the item in a place is the same unique or has the same kind of base.
    fn is_similar(&self, current: Option<u32>) -> bool {
        let Some(other) = current.and_then(|id| self.item(id)) else {
            return false;
        };
        let text = self.text();
        let kind = |text: &str| {
            let base = self.base_of(text)?;
            Some((base.item_type.clone(), base.sub_type.clone()))
        };
        self.is_same_unique(Some(other))
            || (!is_unique(text) && !is_unique(&other.text) && kind(text) == kind(&other.text))
    }

    fn replaced_name(&self, candidate: &Candidate) -> Option<String> {
        let id = candidate.current.filter(|id| *id != self.item_id)?;
        Some(item_name(&self.item(id)?.text).to_owned())
    }
}

impl Candidate {
    fn apply(&self, doc: &mut BuildDocument, item_id: u32) {
        let removes = self.change == ItemChange::Remove;
        match &self.place {
            Place::Slot(name) => {
                assign_item_slot(doc, name, if removes { 0 } else { item_id });
                let slot = active_item_set_mut(doc)
                    .and_then(|set| set.slots.iter_mut().find(|slot| slot.name == *name));
                if let Some(slot) = slot {
                    slot.active = self.change != ItemChange::Deactivate;
                }
            }
            Place::Socket(node) => {
                let Some(spec) = active_spec_mut(doc) else {
                    return;
                };
                if removes {
                    spec.sockets.remove(node);
                } else {
                    spec.sockets.insert(*node, item_id);
                }
            }
        }
    }
}

fn is_unique(text: &str) -> bool {
    text.lines()
        .find_map(|line| line.trim().strip_prefix("Rarity:"))
        .is_some_and(|rarity| {
            let rarity = rarity.trim();
            rarity.eq_ignore_ascii_case("unique") || rarity.eq_ignore_ascii_case("relic")
        })
}

/// The first name line of an item.
fn item_name(text: &str) -> &str {
    text.lines()
        .map(str::trim)
        .find(|line| {
            !line.is_empty() && !line.starts_with("Item Class:") && !line.starts_with("Rarity:")
        })
        .unwrap_or_default()
}
