//! Every weighted list of modifiers that the steps can pick from.

use std::collections::{BTreeSet, HashMap};
use std::sync::atomic::AtomicBool;

use super::{Stop, check};
use crate::Crafting;
use crate::item::{CraftItem, Influence};
use crate::pool::{AffixId, PoolRule, TagId};
use crate::step::{ModFilter, Step};

/// The most lists that the exact way reads.
const MAX_CONTEXTS: usize = 64;

/// Where the weights of a pick come from.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub(super) enum Source<'s> {
    /// A pool, for an item with these influences and these tags from its modifiers.
    Pool {
        rule: &'s PoolRule,
        influences: Vec<Influence>,
        tags: Vec<TagId>,
    },
    /// The list of a step.
    List(&'s [(AffixId, u32)]),
}

/// The lists by source, and what else the steps read of a modifier.
#[derive(Debug, Default)]
pub(super) struct Contexts<'s> {
    pub(super) index: HashMap<Source<'s>, usize>,
    pub(super) weights: Vec<Vec<(AffixId, f64)>>,
    /// Modifiers that do not join others: those that a replacement names, and for a list of all
    /// modifiers those that the item has before the steps.
    pub(super) single: BTreeSet<AffixId>,
    /// Tags that a filter reads.
    pub(super) filter_tags: BTreeSet<TagId>,
    /// Whether a removal reads the modifier level.
    pub(super) reads_level: bool,
    /// Whether some possible lists are missing.
    pub(super) incomplete: bool,
}

/// The pool rules of the steps with the influences that the item can have there.
#[derive(Default)]
struct Walk<'s> {
    pools: Vec<(&'s PoolRule, Vec<Influence>)>,
    influences: Vec<Vec<Influence>>,
}

impl Walk<'_> {
    /// Adds an influence to every item, or only to a part of them.
    fn add_influence(&mut self, influence: Influence, every: bool) {
        let mut changed = self.influences.clone();
        for own in &mut changed {
            if let Err(at) = own.binary_search(&influence) {
                own.insert(at, influence);
            }
        }
        if !every {
            changed.append(&mut self.influences);
        }
        changed.sort_unstable();
        changed.dedup();
        self.influences = changed;
    }
}

impl<'s> Contexts<'s> {
    /// Finds the lists of `steps`. `single_start` keeps the modifiers of `item` apart.
    pub(super) fn new(
        crafting: &Crafting,
        item: &CraftItem,
        steps: &'s [Step],
        single_start: bool,
        cancel: &AtomicBool,
    ) -> Result<Self, Stop> {
        let mut contexts = Self::default();
        if single_start {
            contexts.single.extend(item.affixes());
        }
        let mut walk = Walk {
            pools: Vec::new(),
            influences: vec![item.influences.clone()],
        };
        contexts.walk(steps, true, &mut walk);
        contexts.add_pools(crafting, item, &walk.pools, cancel)?;
        Ok(contexts)
    }

    /// Every modifier of the lists.
    pub(super) fn affixes(&self) -> BTreeSet<AffixId> {
        self.weights.iter().flatten().map(|&(id, _)| id).collect()
    }

    fn insert(&mut self, source: Source<'s>, weights: Vec<(AffixId, f64)>) {
        self.index.insert(source, self.weights.len());
        self.weights.push(weights);
    }

    fn add_list(&mut self, affixes: &'s [(AffixId, u32)]) {
        let source = Source::List(affixes);
        if !self.index.contains_key(&source) {
            let weights = affixes.iter().map(|&(id, weight)| (id, f64::from(weight)));
            self.insert(source, weights.collect());
        }
    }

    /// Keeps apart what `filter` can tell apart.
    fn add_filter(&mut self, filter: &ModFilter) {
        self.filter_tags.extend(filter.tag);
        self.single.extend(filter.among.iter().copied());
    }

    fn walk(&mut self, steps: &'s [Step], certain: bool, walk: &mut Walk<'s>) {
        for step in steps {
            match step {
                Step::AddInfluence(influence) => walk.add_influence(*influence, certain),
                Step::Clear(filter) | Step::Fracture(filter) => {
                    self.add_filter(filter);
                }
                Step::Remove {
                    filter,
                    lowest_level,
                    ..
                } => {
                    self.add_filter(filter);
                    self.reads_level |= lowest_level;
                }
                Step::AddOneOf { affixes, .. } => self.add_list(affixes),
                Step::Roll { rule, .. } | Step::Reveal { rule, .. } => {
                    if let Step::Reveal { guaranteed, .. } = step {
                        self.filter_tags.extend(guaranteed);
                    }
                    let influences = walk.influences.iter().cloned();
                    walk.pools.extend(influences.map(|own| (rule, own)));
                }
                Step::ReplaceOneOf(pairs) => {
                    let affixes = pairs.iter().flat_map(|&(old, new)| [old, new]);
                    self.single.extend(affixes);
                }
                Step::Chance { steps, .. } => self.walk(steps, false, walk),
                Step::SetRarity(_)
                | Step::Corrupt
                | Step::AddUnrevealed { .. }
                | Step::SetImplicit { .. } => {}
            }
        }
    }

    /// Adds the pools for each set of tags that the modifiers of an item can give it.
    fn add_pools(
        &mut self,
        crafting: &Crafting,
        item: &CraftItem,
        pools: &[(&'s PoolRule, Vec<Influence>)],
        cancel: &AtomicBool,
    ) -> Result<(), Stop> {
        if pools.is_empty() {
            return Ok(());
        }
        let listed = self.weights.iter().flatten().map(|&(id, _)| id);
        let mut added: BTreeSet<Vec<TagId>> = listed
            .chain(self.single.iter().copied())
            .chain(item.affixes())
            .map(|affix| crafting.weight_tags_of(affix))
            .collect();
        // The tags of the present item come first, so that they have pools at the limit too.
        let mut sets = vec![crafting.weight_tags(item)];
        if !sets[0].is_empty() {
            sets.push(Vec::new());
        }
        let mut done = 0;
        while done < sets.len() {
            let tags = sets[done].clone();
            done += 1;
            for (rule, influences) in pools {
                check(cancel)?;
                let source = Source::Pool {
                    rule,
                    influences: influences.clone(),
                    tags: tags.clone(),
                };
                if self.index.contains_key(&source) {
                    continue;
                }
                if self.weights.len() >= MAX_CONTEXTS {
                    self.incomplete = true;
                    return Ok(());
                }
                let mut probe = CraftItem::new(item.base, item.item_level);
                probe.influences.clone_from(influences);
                probe.extra_tags.clone_from(&item.extra_tags);
                probe.extra_tags.extend(&tags);
                let pool = crafting.build_pool(&probe, rule);
                let weights: Vec<_> = pool.entries().map(|e| (e.affix, e.weight)).collect();
                added.extend(weights.iter().map(|&(id, _)| crafting.weight_tags_of(id)));
                self.insert(source, weights);
            }
            add_unions(&mut sets, done, &added);
        }
        Ok(())
    }
}

/// Adds the unions of the first `done` sets with each set of `added`.
fn add_unions(sets: &mut Vec<Vec<TagId>>, done: usize, added: &BTreeSet<Vec<TagId>>) {
    for at in 0..done {
        for more in added {
            let union: BTreeSet<TagId> = sets[at].iter().chain(more).copied().collect();
            let union: Vec<TagId> = union.into_iter().collect();
            if !sets.contains(&union) {
                sets.push(union);
            }
        }
    }
}

impl Crafting {
    /// The tags of `affix` that change later spawn weights, sorted.
    pub(super) fn weight_tags_of(&self, affix: AffixId) -> Vec<TagId> {
        let tags: BTreeSet<TagId> = self
            .affix(affix)
            .adds_tags
            .iter()
            .copied()
            .filter(|&tag| self.is_weight_tag(tag))
            .collect();
        tags.into_iter().collect()
    }
}
