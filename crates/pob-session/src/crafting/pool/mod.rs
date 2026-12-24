//! The modifier pool page: what can roll on the item, by side and tier group.

#[cfg(test)]
mod tests;
mod tiers;

use std::collections::{BTreeMap, HashMap};

use pob_build::CancelToken;
use pob_craft::item::{CraftItem, Rarity};
use pob_craft::method::{Assumptions, Method, NotUsable};
use pob_craft::odds::Basis;
use pob_craft::pool::{AffixId, GroupId, Slot};
use pob_craft::step::Step;
use pob_data_gen::game_data::AffixType;

use super::estimate::EstimateReason;
use super::steps::before_random;
use super::{CraftingGame, text};
pub(super) use tiers::BaseTiers;

/// The modifiers of a pool.
#[derive(Debug, Clone, PartialEq)]
pub struct PoolView {
    /// The tier groups by their text.
    pub groups: Vec<TierGroup>,
    /// Why the chances are estimates.
    pub reasons: Vec<EstimateReason>,
}

/// The tiers of a modifier.
#[derive(Debug, Clone, PartialEq)]
pub struct TierGroup {
    /// Its side, or `None` for an implicit modifier.
    pub slot: Option<Slot>,
    /// The lines with `#` in place of the numbers.
    pub text: String,
    /// The tags that say what the modifier does.
    pub tags: Vec<String>,
    /// Sum of the weights of the tiers that can roll now.
    pub weight: f64,
    /// Chance of one of the tiers, from 0 to 1.
    pub chance: f64,
    /// The text of the chance.
    pub chance_text: String,
    /// The tiers, the highest level first.
    pub tiers: Vec<Tier>,
}

/// One tier of a modifier.
#[derive(Debug, Clone, PartialEq)]
pub struct Tier {
    /// The modifier.
    pub affix: AffixId,
    /// Its tier and the number of tiers. `None` when the base does not roll it.
    pub tier: Option<(usize, usize)>,
    /// Client name.
    pub name: String,
    /// The lines with the ranges of their values.
    pub lines: Vec<String>,
    /// Required item level.
    pub level: u16,
    /// Its weight. `None` when a method adds it without a roll of the pool.
    pub weight: Option<f64>,
    /// Its chance, from 0 to 1.
    pub chance: f64,
    /// The text of the chance.
    pub chance_text: String,
    /// Why it cannot roll now.
    pub blocked: Option<NotUsable>,
}

/// A modifier before it is in its group.
struct Entry {
    affix: AffixId,
    weight: Option<f64>,
    chance: f64,
    blocked: Option<NotUsable>,
}

impl PoolView {
    /// The groups of one side with each word of `search` in their texts, names, or tags.
    pub fn side<'a>(&'a self, slot: Slot, search: &'a str) -> impl Iterator<Item = &'a TierGroup> {
        self.groups
            .iter()
            .filter(move |group| group.slot == Some(slot) && group.matches(search))
    }

    fn new(
        game: &CraftingGame,
        item: &CraftItem,
        entries: Vec<Entry>,
        reasons: Vec<EstimateReason>,
    ) -> Self {
        let engine = game.engine();
        let tiers = BaseTiers::of(game, item);
        // The implicit modifiers of one client group can have different effects.
        let mut groups: BTreeMap<(GroupId, AffixType, String), Vec<Entry>> = BTreeMap::new();
        for entry in entries {
            let affix = engine.affix(entry.affix);
            let key = (affix.group, affix.kind, game.tier_group_text(entry.affix));
            groups.entry(key).or_default().push(entry);
        }
        let mut groups: Vec<TierGroup> = groups
            .into_values()
            .map(|entries| TierGroup::new(game, &tiers, entries))
            .collect();
        groups.sort_by(|a, b| (a.slot, &a.text).cmp(&(b.slot, &b.text)));
        Self { groups, reasons }
    }
}

impl TierGroup {
    fn new(game: &CraftingGame, tiers: &BaseTiers, mut entries: Vec<Entry>) -> Self {
        let engine = game.engine();
        entries.sort_by_key(|entry| {
            let level = engine.affix(entry.affix).level;
            (std::cmp::Reverse(level), entry.affix)
        });
        let open = entries.iter().filter(|entry| entry.blocked.is_none());
        let weight = open.filter_map(|entry| entry.weight).sum();
        let chance = entries.iter().map(|entry| entry.chance).sum();
        let first = engine.affix(entries[0].affix);
        Self {
            slot: first.slot(),
            text: game.tier_group_text(entries[0].affix),
            tags: first
                .mod_tags
                .iter()
                .map(|&tag| engine.tag_name(tag).to_owned())
                .collect(),
            weight,
            chance,
            chance_text: text::percent(chance),
            tiers: entries
                .into_iter()
                .map(|entry| Tier {
                    affix: entry.affix,
                    tier: tiers.get(entry.affix),
                    name: game.affix_def(entry.affix).affix_name.clone(),
                    lines: game.affix_lines(entry.affix).to_vec(),
                    level: engine.affix(entry.affix).level,
                    weight: entry.weight,
                    chance: entry.chance,
                    chance_text: text::percent(entry.chance),
                    blocked: entry.blocked,
                })
                .collect(),
        }
    }

    /// Whether each word of `search` is in the text, a tag, or a tier name.
    #[must_use]
    pub fn matches(&self, search: &str) -> bool {
        let names = self.tiers.iter().map(|tier| tier.name.as_str());
        let tags = self.tags.iter().map(String::as_str);
        let words: Vec<&str> = [self.text.as_str()]
            .into_iter()
            .chain(tags)
            .chain(names)
            .collect();
        text::has_words(&words.join(" "), search)
    }
}

/// The modifiers of the base, with the chance that the next modifier is this one. A normal item
/// counts as a rare one, and so does a magic item without an open side.
#[must_use]
pub fn next_modifier_pool(game: &CraftingGame, item: &CraftItem) -> PoolView {
    let engine = game.engine();
    let mut item = item.clone();
    let magic = item.rarity == Rarity::Magic && !engine.open_sides(&item, None).is_empty();
    if !magic {
        item.rarity = Rarity::Rare;
    }
    let Some(rule) = engine.base_rule(&item) else {
        return PoolView::new(game, &item, Vec::new(), Vec::new());
    };
    let chances: HashMap<AffixId, f64> = engine
        .pool(&item, &rule)
        .into_iter()
        .map(|line| (line.entry.affix, line.chance))
        .collect();
    let highest = CraftItem {
        item_level: u16::MAX,
        ..item.clone()
    };
    let blocked = |affix: AffixId, slot| {
        if engine.affix(affix).level > item.item_level {
            Some(NotUsable::ItemLevel)
        } else if engine.open_slots(&item, slot) == 0 {
            Some(NotUsable::NoOpenSlot)
        } else {
            (!engine.fits(&item, affix)).then_some(NotUsable::TakenFamily)
        }
    };
    let entries = engine
        .build_pool(&highest, &rule)
        .entries()
        .map(|entry| Entry {
            affix: entry.affix,
            weight: Some(entry.weight),
            chance: chances.get(&entry.affix).copied().unwrap_or(0.0),
            blocked: blocked(entry.affix, entry.slot),
        })
        .collect();
    let reasons = EstimateReason::of(game, &[], Basis::Exact);
    PoolView::new(game, &item, entries, reasons)
}

/// The modifiers that `item` can have after `method`, with the chance that it then has them. A
/// reveal counts its first option. It can take some time, so call it on a background thread.
/// `None` after a cancel.
///
/// # Errors
///
/// Returns the reason when the item cannot take the method.
pub fn method_pool(
    game: &CraftingGame,
    item: &CraftItem,
    method: &Method,
    assumptions: &Assumptions,
    cancel: &CancelToken,
) -> Result<Option<PoolView>, NotUsable> {
    let engine = game.engine();
    let steps = engine.steps(item, method, assumptions)?;
    let Some(chances) = engine.chance_by_affix(item, &steps, cancel.flag()) else {
        return Ok(None);
    };
    let rolled = before_random(engine, item, &steps);
    let mut weights = HashMap::new();
    for step in &steps {
        if let Step::Roll { rule, .. } | Step::Reveal { rule, .. } = step {
            let pool = engine.build_pool(&rolled, rule);
            weights.extend(pool.entries().map(|entry| (entry.affix, entry.weight)));
        }
    }
    let basis = chances
        .iter()
        .map(|(_, odds)| odds.basis)
        .find(|basis| *basis != Basis::Exact)
        .unwrap_or(Basis::Exact);
    let entries = chances
        .into_iter()
        .map(|(affix, odds)| Entry {
            affix,
            weight: weights.get(&affix).copied(),
            chance: odds.chance,
            blocked: None,
        })
        .collect();
    let reasons = EstimateReason::of(game, &steps, basis);
    Ok(Some(PoolView::new(game, item, entries, reasons)))
}
