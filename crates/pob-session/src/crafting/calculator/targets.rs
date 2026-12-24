//! The modifiers that a player can ask for.

use std::collections::BTreeMap;

use pob_craft::item::CraftItem;
use pob_craft::pool::{AffixId, GroupId, Slot};
use pob_craft::target::Requirement;
use pob_data_gen::game_data::AffixType;

use crate::crafting::steps::{AddedAffixes, plain_items};
use crate::crafting::{CraftingGame, text};

/// A modifier with its tiers, for one wanted or blocked line of a target.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TargetGroup {
    /// Its side, or `None` for an implicit modifier.
    pub slot: Option<Slot>,
    /// The lines with `#` in place of the numbers.
    pub text: String,
    /// The tiers, the highest level first, then the highest values.
    pub tiers: Vec<TargetTier>,
}

/// A tier. Several methods can have their own copy of the same modifier.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TargetTier {
    /// The lines with the ranges of their values.
    pub lines: Vec<String>,
    /// Required item level.
    pub level: u16,
    /// The copies of the modifier.
    pub affixes: Vec<AffixId>,
}

impl TargetGroup {
    /// A requirement that takes the tier at `lowest` and all tiers above it.
    #[must_use]
    pub fn requirement(&self, lowest: usize) -> Requirement {
        let tiers = self.tiers.iter().take(lowest + 1);
        Requirement(
            tiers
                .flat_map(|tier| tier.affixes.iter().copied())
                .collect(),
        )
    }

    /// Whether the text has each word of `search`.
    #[must_use]
    pub fn matches(&self, search: &str) -> bool {
        text::has_words(&self.text, search)
    }
}

/// Every modifier that a method can put on an item of the base, level, and influences of `item`,
/// by side and text. It reads all methods, so call it on a background thread.
#[must_use]
pub fn target_groups(game: &CraftingGame, item: &CraftItem) -> Vec<TargetGroup> {
    let engine = game.engine();
    let assumptions = engine.equal_assumptions();
    let mut added = AddedAffixes::default();
    for item in plain_items(item) {
        if let Some(rule) = engine.base_rule(&item) {
            added.add_pool(engine, &item, &rule);
        }
        for info in engine.methods(&item) {
            if let Ok(steps) = engine.steps(&item, &info.method, &assumptions) {
                added.add_steps(engine, &item, &steps);
            }
        }
    }
    // The implicit modifiers of one client group can have different effects.
    let mut groups: BTreeMap<(AffixType, GroupId, String), Vec<AffixId>> = BTreeMap::new();
    for affix in added.affixes {
        let def = engine.affix(affix);
        let key = (def.kind, def.group, game.tier_group_text(affix));
        groups.entry(key).or_default().push(affix);
    }
    let mut groups: Vec<TargetGroup> = groups
        .into_values()
        .map(|affixes| target_group(game, affixes))
        .collect();
    groups.sort_by(|a, b| (a.slot, &a.text).cmp(&(b.slot, &b.text)));
    groups
}

/// The sum of the numbers of `lines`. Modifiers with the same text and level compare by it.
fn value_sum(lines: &[String]) -> f64 {
    lines
        .iter()
        .flat_map(|line| line.split(|part: char| !part.is_ascii_digit() && part != '.'))
        .filter_map(|number| number.parse::<f64>().ok())
        .sum()
}

fn target_group(game: &CraftingGame, mut affixes: Vec<AffixId>) -> TargetGroup {
    let engine = game.engine();
    affixes.sort_by(|&a, &b| {
        let level = |affix| engine.affix(affix).level;
        let values = |affix| value_sum(game.affix_lines(affix));
        level(b)
            .cmp(&level(a))
            .then(values(b).total_cmp(&values(a)))
            .then(a.cmp(&b))
    });
    let first = affixes[0];
    let mut tiers: Vec<TargetTier> = Vec::new();
    for affix in affixes {
        let lines = game.affix_lines(affix);
        match tiers.iter_mut().find(|tier| tier.lines == lines) {
            Some(tier) => tier.affixes.push(affix),
            None => tiers.push(TargetTier {
                lines: lines.to_vec(),
                level: engine.affix(affix).level,
                affixes: vec![affix],
            }),
        }
    }
    TargetGroup {
        slot: engine.affix(first).slot(),
        text: game.tier_group_text(first),
        tiers,
    }
}
