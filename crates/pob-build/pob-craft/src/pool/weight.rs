//! The spawn weight rule of modifiers, and the influence tags that it reads.

use pob_data_gen::game_data::BaseItemDef;

/// The weight that `Elevated` modifiers have on an item with their influence, as upstream gives it.
const ELEVATED_WEIGHT: u32 = 1000;

/// The tags of an item, with those of its influences.
pub trait ItemTags<Tag> {
    /// Whether the item has `tag`.
    fn has(&self, tag: Tag) -> bool;
    /// Whether an influence of the item gives it `tag`.
    fn is_influence_tag(&self, tag: Tag) -> bool;
}

/// The spawn weight of a modifier on an item, and the tag that gave it.
///
/// The first tag of `weights` that the item has gives the weight. The first tag of `multipliers`
/// that the item has scales it in percent. Mirrors upstream `ItemClass:GetModSpawnWeight`: an
/// `elevated` modifier has the weight 1000 on an item with its influence. `None` when the modifier
/// cannot roll.
pub fn spawn_weight<Tag: Copy>(
    mut weights: impl Iterator<Item = (Tag, u32)>,
    mut multipliers: impl Iterator<Item = (Tag, u32)>,
    elevated: bool,
    tags: &impl ItemTags<Tag>,
) -> Option<(u32, Tag)> {
    let (tag, weight) = weights.find(|&(tag, _)| tags.has(tag))?;
    let base = if elevated && tags.is_influence_tag(tag) {
        ELEVATED_WEIGHT
    } else {
        weight
    };
    let percent = multipliers
        .find(|&(tag, _)| tags.has(tag))
        .map_or(100, |(_, percent)| percent);
    let scaled = u32::try_from(u64::from(base) * u64::from(percent) / 100).unwrap_or(u32::MAX);
    (scaled > 0).then_some((scaled, tag))
}

/// The tags that the influence `key` (`shaper`, `cleansing`, ...) gives an item of `base`.
#[must_use]
pub fn influence_tags(base: &BaseItemDef, key: &str) -> Vec<String> {
    if let Some(tag) = base.influence_tags.get(key) {
        return vec![tag.clone()];
    }
    base.tags
        .iter()
        .filter(|tag| *tag != "default")
        .map(|tag| format!("{tag}_{key}"))
        .collect()
}
