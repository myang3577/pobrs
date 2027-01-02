//! The affixes that a base item can have, without an item.

use std::collections::{BTreeMap, HashSet};

use pob_core::Game;
use pob_data_gen::game_data::{AffixSource, BaseItemDef, ClusterJewelSkillDef, ItemAffixDef};

use super::pool::{
    AffixGroupOption, EffectiveItemTags, affix_spawn_weight, group_affixes, insert_influence_tags,
    is_elevated_affix,
};
use crate::GameData;
use crate::build_state::items::craft::source::base_sources;

/// The `PoE` 1 influences that add affixes to the pools of a base.
const INFLUENCES: [&str; 6] = [
    "Shaper", "Elder", "Crusader", "Redeemer", "Hunter", "Warlord",
];

/// The affixes that a base can have.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct BaseAffixes {
    /// The affixes of each source that every item of the base can have.
    pub groups: Vec<AffixGroupOption>,
    /// The affixes that each influence adds (`PoE` 1), by the name of the influence.
    pub influences: Vec<(&'static str, Vec<AffixGroupOption>)>,
    /// The lowest and the highest weight of each affix of a cluster jewel whose weight depends on
    /// the skill of the jewel, by the ID of the affix. The lowest is 0 when a skill excludes the
    /// affix. The tier has the highest weight.
    pub weight_ranges: BTreeMap<String, (u32, u32)>,
}

/// The affixes that an item of `base` can have. A cluster jewel has the affixes of its `skill`, or
/// of all of its skills without one. A `PoE` 2 affix has its estimated weight, or the weight 1 when
/// none is known.
#[must_use]
pub fn base_affixes(
    game_data: &GameData,
    base: &BaseItemDef,
    skill: Option<&ClusterJewelSkillDef>,
) -> BaseAffixes {
    let data = &game_data.data;
    let game = data.game;
    let mut tags: HashSet<String> = base.tags.iter().cloned().collect();
    tags.insert("default".to_owned());
    let skills = skill.map_or_else(
        || {
            let jewel = data.cluster_jewel_by_base(&base.name);
            jewel.map_or(&[][..], |jewel| jewel.skills.as_slice())
        },
        std::slice::from_ref,
    );
    // An item has one skill, so each skill has its own weights.
    let variants: Vec<EffectiveItemTags> = if skills.is_empty() {
        vec![EffectiveItemTags::from_tags(tags.clone())]
    } else {
        let with_skill = |skill: &str| {
            let mut tags = tags.clone();
            tags.insert(skill.to_owned());
            EffectiveItemTags::from_tags(tags)
        };
        skills.iter().map(|skill| with_skill(&skill.tag)).collect()
    };
    let sources: Vec<AffixSource> = base_sources(game, base).collect();
    let estimated = data
        .spawn_weights
        .as_ref()
        .zip(base.base_id.as_deref())
        .and_then(|(weights, base_id)| weights.of_base(base_id));
    let weight_of = |affix: &ItemAffixDef, tags: &EffectiveItemTags| {
        affix_spawn_weight(affix, Some(base), tags).map_or(0, |weight| {
            let estimated = estimated.and_then(|weights| weights.get(&affix.id));
            estimated.copied().unwrap_or(weight)
        })
    };
    let mut weight_ranges = BTreeMap::new();
    let mut plain: Vec<(&ItemAffixDef, u32)> = Vec::new();
    for affix in &data.item_affixes {
        if !sources.contains(&affix.source) {
            continue;
        }
        let weights = variants.iter().map(|tags| weight_of(affix, tags));
        let (low, high) = weights.fold((u32::MAX, 0), |(low, high), weight| {
            (low.min(weight), high.max(weight))
        });
        if high == 0 {
            continue;
        }
        plain.push((affix, high));
        if low != high {
            weight_ranges.insert(affix.id.clone(), (low, high));
        }
    }
    let known: HashSet<&str> = plain.iter().map(|(affix, _)| affix.id.as_str()).collect();
    let influences = INFLUENCES
        .into_iter()
        .filter(|_| game == Game::Poe1 && sources.contains(&AffixSource::Explicit))
        .filter_map(|name| {
            let mut tags = EffectiveItemTags::from_tags(tags.clone());
            insert_influence_tags(base, &[name], &mut tags);
            let added = data
                .item_affixes
                .iter()
                .filter(|affix| affix.source == AffixSource::Explicit)
                .filter(|affix| !known.contains(affix.id.as_str()))
                .filter_map(|affix| Some((affix, affix_spawn_weight(affix, Some(base), &tags)?)))
                // Only a craft gives an elevated modifier, so the client has no weight for it.
                .map(|(affix, weight)| (affix, if is_elevated_affix(affix) { 0 } else { weight }));
            let groups = group_affixes(game, added, data);
            (!groups.is_empty()).then_some((name, groups))
        })
        .collect();
    BaseAffixes {
        groups: group_affixes(game, plain, data),
        influences,
        weight_ranges,
    }
}

/// The affixes of `source` for any item: those that the spawn tag `tag` lets an item roll, or all
/// of them without a tag.
#[must_use]
pub fn source_affixes(
    game_data: &GameData,
    source: AffixSource,
    tag: Option<&str>,
) -> Vec<AffixGroupOption> {
    let data = &game_data.data;
    let tags = tag.map(|tag| EffectiveItemTags::from_tags(HashSet::from([tag.to_owned()])));
    let affixes = data.item_affixes.iter();
    let affixes = affixes.filter(|affix| affix.source == source);
    let weighted = affixes.filter_map(|affix| match &tags {
        Some(tags) => Some((affix, affix_spawn_weight(affix, None, tags)?)),
        // No item gives the affixes a weight.
        None => Some((affix, 0)),
    });
    group_affixes(data.game, weighted, data)
}
