//! Modifiers in the form that the exact way reads.
//!
//! A *unit* holds the modifiers of a family that no step and no part of the target can tell apart,
//! for example the tiers below the wanted one. A *class* holds families with the same units and
//! the same weights in every list. The items of the exact way hold one modifier for each unit, its
//! *stand-in*, so the number of modifiers of a class on an item is all that remains of the choice
//! between its families.

use std::collections::{BTreeMap, HashMap};

use super::Stop;
use super::contexts::{Contexts, Source};
use crate::Crafting;
use crate::item::{CraftItem, ItemMod};
use crate::pool::{AffixId, FamilyId, Slot, TagId};
use crate::target::Target;

/// What the steps and the target read of a modifier, besides its families and weights.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
struct Signature {
    slot: Option<Slot>,
    meets: u64,
    blocked: bool,
    tags: Vec<TagId>,
    allowed_slots: [i8; 2],
    filter_tags: Vec<TagId>,
    level: Option<u16>,
    /// The modifier itself, when it does not join others.
    single: Option<AffixId>,
    /// The weights in relation to each other, as bits. Only when the result lists each modifier:
    /// then the modifiers of a unit have a constant share of its weight.
    ratios: Vec<u64>,
}

/// Modifiers that are the same for the steps and the target.
#[derive(Debug, Clone)]
pub(super) struct Unit {
    /// The stand-in.
    pub(super) affix: AffixId,
    pub(super) class: usize,
    /// Bits of the requirements that it meets.
    pub(super) meets: u64,
    pub(super) blocked: bool,
    /// Tags that it gives to the item and that weights read.
    pub(super) tags: Vec<TagId>,
    /// More prefixes and suffixes that it allows.
    pub(super) allowed_slots: [i8; 2],
    /// Modifiers with their share in the unit of one family.
    members: Vec<(AffixId, f64)>,
}

/// A unit of a list, with its weight for one family.
#[derive(Debug, Clone, Copy)]
pub(super) struct Entry {
    pub(super) unit: usize,
    pub(super) class: usize,
    pub(super) slot: Slot,
    pub(super) weight: f64,
}

/// The units, classes, and lists for one chance.
pub(super) struct Model<'a> {
    pub(super) crafting: &'a Crafting,
    pub(super) units: Vec<Unit>,
    /// Number of families of each class.
    pub(super) class_sizes: Vec<u32>,
    /// Units that meet a requirement.
    pub(super) wanted: Vec<(usize, Slot)>,
    /// The wanted modifiers, or `None` when the result lists each modifier.
    pub(super) target: Option<&'a Target>,
    unit_of: HashMap<AffixId, usize>,
    index: &'a HashMap<Source<'a>, usize>,
    entries: Vec<Vec<Entry>>,
}

/// One family with its units, before the classes are known.
type Group = Vec<(Signature, Vec<AffixId>)>;

/// The signature and the weights of each unit of a class.
type Profile = Vec<(Signature, Vec<u64>)>;

/// The weights of a modifier or unit in each list.
type Weights = BTreeMap<AffixId, Vec<f64>>;

impl<'a> Model<'a> {
    /// Joins the modifiers of `contexts` and `item`.
    pub(super) fn new(
        crafting: &'a Crafting,
        item: &CraftItem,
        contexts: &'a Contexts<'a>,
        target: Option<&'a Target>,
    ) -> Result<Self, Stop> {
        let requirements = target.map_or(0, |target| target.required.len());
        // An item that already breaks a rule has no place in the classes.
        if contexts.incomplete || requirements > 64 || !crafting.is_valid(item) {
            return Err(Stop::TooLarge);
        }
        let mut model = Self {
            crafting,
            units: Vec::new(),
            class_sizes: Vec::new(),
            wanted: Vec::new(),
            target,
            unit_of: HashMap::new(),
            index: &contexts.index,
            entries: vec![Vec::new(); contexts.weights.len()],
        };
        let weights = weights(contexts, item);
        let mut classes: BTreeMap<Profile, Vec<Group>> = BTreeMap::new();
        for (group, exclusive) in model.groups(&weights, contexts) {
            if exclusive {
                let profile = group
                    .iter()
                    .map(|(signature, affixes)| {
                        let sums = sum(&weights, affixes);
                        (
                            signature.clone(),
                            sums.iter().map(|w| w.to_bits()).collect(),
                        )
                    })
                    .collect();
                classes.entry(profile).or_default().push(group);
            } else {
                model.add_class(&[group], &weights)?;
            }
        }
        for groups in classes.values() {
            model.add_class(groups, &weights)?;
        }
        Ok(model)
    }

    /// The unit of a modifier.
    pub(super) fn unit(&self, affix: AffixId) -> Result<usize, Stop> {
        self.unit_of.get(&affix).copied().ok_or(Stop::TooLarge)
    }

    /// The units of the known modifiers of `item`.
    pub(super) fn units_on(&self, item: &CraftItem) -> Result<Vec<usize>, Stop> {
        item.affixes().map(|affix| self.unit(affix)).collect()
    }

    /// The list of `source`.
    pub(super) fn entries(&self, source: &Source<'_>) -> Result<&[Entry], Stop> {
        let at = self.index.get(source).ok_or(Stop::TooLarge)?;
        Ok(&self.entries[*at])
    }

    /// Bits of the requirements that `affix` meets.
    pub(super) fn meets(&self, affix: AffixId) -> u64 {
        let required = self.target.map_or(&[][..], |target| &target.required);
        required
            .iter()
            .enumerate()
            .filter(|(_, need)| need.0.contains(&affix))
            .fold(0, |bits, (at, _)| bits | 1 << at)
    }

    /// Whether the result depends on the implicit modifier `affix`.
    pub(super) fn reads_implicit(&self, affix: AffixId) -> bool {
        self.target.is_none() || self.meets(affix) != 0 || self.blocks(affix)
    }

    /// Whether the item must not have `affix`.
    pub(super) fn blocks(&self, affix: AffixId) -> bool {
        self.target
            .is_some_and(|target| target.blocked.contains(&affix))
    }

    /// `item` with stand-ins, in the order that makes equal items the same.
    pub(super) fn canonical(&self, mut item: CraftItem) -> Result<CraftItem, Stop> {
        for item_mod in &mut item.mods {
            if let ItemMod::Known { affix, .. } = item_mod {
                *affix = self.units[self.unit(*affix)?].affix;
            }
        }
        item.implicits.retain(|affix| self.reads_implicit(*affix));
        // The order of the unrevealed modifiers says which one a reveal changes first.
        item.mods.sort_by_key(|item_mod| match *item_mod {
            ItemMod::Known {
                affix,
                slot,
                kind,
                fractured,
            } => (false, Some((affix, slot, kind, fractured))),
            ItemMod::Unrevealed { .. } => (true, None),
        });
        Ok(item)
    }

    /// The modifiers of `unit` with their shares of its chance.
    pub(super) fn members(&self, unit: usize) -> impl Iterator<Item = (AffixId, f64)> {
        let families = f64::from(self.class_sizes[self.units[unit].class]);
        self.units[unit]
            .members
            .iter()
            .map(move |&(affix, share)| (affix, share / families))
    }

    /// The units of each family or set of linked families, and whether its units all exclude each
    /// other.
    fn groups(&self, weights: &Weights, contexts: &Contexts<'_>) -> Vec<(Group, bool)> {
        let mut units: BTreeMap<(Vec<FamilyId>, Signature), Vec<AffixId>> = BTreeMap::new();
        for (&affix, own) in weights {
            let mut families = self.crafting.affix(affix).families.clone();
            families.sort_unstable();
            families.dedup();
            let signature = self.signature(affix, own, contexts);
            units.entry((families, signature)).or_default().push(affix);
        }
        let mut linked: Vec<(Vec<FamilyId>, Group, bool)> = Vec::new();
        for ((families, signature), affixes) in units {
            let unit = (signature, affixes);
            // Without a family, a modifier excludes nothing, not even itself.
            let mut joined = (families.clone(), vec![unit], !families.is_empty());
            let (mut touching, rest): (Vec<_>, Vec<_>) = linked
                .into_iter()
                .partition(|(own, _, _)| own.iter().any(|family| families.contains(family)));
            linked = rest;
            for (own, group, exclusive) in touching.drain(..) {
                joined.2 &= exclusive && own == joined.0;
                joined.0.extend(own);
                joined.0.sort_unstable();
                joined.0.dedup();
                joined.1.extend(group);
            }
            linked.push(joined);
        }
        linked
            .into_iter()
            .map(|(_, mut group, exclusive)| {
                group.sort_unstable();
                (group, exclusive)
            })
            .collect()
    }

    fn signature(&self, id: AffixId, weights: &[f64], contexts: &Contexts<'_>) -> Signature {
        let affix = self.crafting.affix(id);
        let highest = weights.iter().copied().fold(0.0, f64::max);
        let ratios = if self.target.is_none() && highest > 0.0 {
            weights.iter().map(|w| (w / highest).to_bits()).collect()
        } else {
            Vec::new()
        };
        Signature {
            slot: affix.slot(),
            meets: self.meets(id),
            blocked: self.blocks(id),
            tags: self.crafting.weight_tags_of(id),
            allowed_slots: affix.allowed_slots,
            filter_tags: contexts
                .filter_tags
                .iter()
                .copied()
                .filter(|&tag| affix.has_tag(tag))
                .collect(),
            level: contexts.reads_level.then_some(affix.level),
            single: contexts.single.contains(&id).then_some(id),
            ratios,
        }
    }

    /// Adds a class of `groups`, whose units are the same in the same order.
    fn add_class(&mut self, groups: &[Group], weights: &Weights) -> Result<(), Stop> {
        let class = self.class_sizes.len();
        let size = u32::try_from(groups.len()).map_err(|_| Stop::TooLarge)?;
        self.class_sizes.push(size);
        let Some(first) = groups.first() else {
            return Ok(());
        };
        for (at, (signature, affixes)) in first.iter().enumerate() {
            let unit = self.units.len();
            let sums = sum(weights, affixes);
            if let Some(slot) = signature.slot {
                self.add_entries((unit, class, slot), &sums);
                if signature.meets != 0 {
                    self.wanted.push((unit, slot));
                }
            }
            let mut members = Vec::new();
            for affix in groups.iter().flat_map(|group| &group[at].1) {
                self.unit_of.insert(*affix, unit);
                members.push((*affix, share(&weights[affix], &sums)));
            }
            self.units.push(Unit {
                affix: affixes[0],
                class,
                meets: signature.meets,
                blocked: signature.blocked,
                tags: signature.tags.clone(),
                allowed_slots: signature.allowed_slots,
                members,
            });
        }
        Ok(())
    }

    /// Adds a unit to each list where it has a weight.
    fn add_entries(&mut self, (unit, class, slot): (usize, usize, Slot), weights: &[f64]) {
        for (entries, &weight) in self.entries.iter_mut().zip(weights) {
            if weight > 0.0 {
                entries.push(Entry {
                    unit,
                    class,
                    slot,
                    weight,
                });
            }
        }
    }
}

/// The weights of each modifier in each list. The modifiers of `item` and those that do
/// not join others are in it too.
fn weights(contexts: &Contexts<'_>, item: &CraftItem) -> Weights {
    let zero = vec![0.0; contexts.weights.len()];
    let mut weights: Weights = item
        .affixes()
        .chain(contexts.single.iter().copied())
        .map(|affix| (affix, zero.clone()))
        .collect();
    for (at, list) in contexts.weights.iter().enumerate() {
        for &(affix, weight) in list {
            weights.entry(affix).or_insert_with(|| zero.clone())[at] += weight;
        }
    }
    weights
}

/// The weights of a unit in each list.
fn sum(weights: &Weights, affixes: &[AffixId]) -> Vec<f64> {
    let mut sums: Vec<f64> = Vec::new();
    for own in affixes.iter().filter_map(|affix| weights.get(affix)) {
        sums.resize(own.len(), 0.0);
        for (sum, weight) in sums.iter_mut().zip(own) {
            *sum += weight;
        }
    }
    sums
}

/// The share of a modifier in its unit. It is the same in every list that has the unit. A unit
/// without weights has only one modifier, when the result lists each modifier.
fn share(own: &[f64], unit: &[f64]) -> f64 {
    own.iter()
        .zip(unit)
        .find(|(_, sum)| **sum > 0.0)
        .map_or(1.0, |(own, sum)| own / sum)
}
