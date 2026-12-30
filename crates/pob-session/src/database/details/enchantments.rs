//! The enchantments of a cluster jewel (`PoE` 1). They are the variants of its item text, so the
//! card, the drop-down, and the search treat them as the variants of a unique item.

use pob_build::{ClusterJewelSkillDef, GameData};

use super::ItemText;

/// The name of the drop-down.
pub(super) const LABEL: &str = "Enchantment";
/// The first variant, which has the modifiers of all enchantments.
const ANY: &str = "Any";
const ANY_ID: u32 = 1;

/// The enchantments of the base `base_name`, by name. Empty for a base that is not a cluster jewel.
fn skills<'a>(game_data: &'a GameData, base_name: &str) -> Vec<&'a ClusterJewelSkillDef> {
    let jewel = game_data.data.cluster_jewel_by_base(base_name);
    let mut skills: Vec<_> = jewel.map_or_default(|jewel| jewel.skills.iter().collect());
    skills.sort_by_key(|skill| skill.name.to_ascii_lowercase());
    skills
}

pub(super) fn has_enchantments(game_data: &GameData, base_name: &str) -> bool {
    game_data.data.cluster_jewel_by_base(base_name).is_some()
}

/// The texts of the enchantments of the base `base_name` that a search finds.
pub(in crate::database) fn search_lines(game_data: &GameData, base_name: &str) -> Vec<String> {
    let skills = skills(game_data, base_name).into_iter();
    skills
        .flat_map(|skill| std::iter::once(&skill.name).chain(&skill.enchant))
        .cloned()
        .collect()
}

/// The lines of the item text of the base `base_name` that make its enchantments variants.
pub(super) fn variant_lines(game_data: &GameData, base_name: &str) -> Vec<String> {
    let skills = skills(game_data, base_name);
    if skills.is_empty() {
        return Vec::new();
    }
    let names = skills.iter().map(|skill| skill.name.as_str());
    let names = std::iter::once(ANY).chain(names);
    let enchants: Vec<String> = (ANY_ID + 1..)
        .zip(&skills)
        .flat_map(|(id, skill)| {
            let lines = skill.enchant.iter();
            lines.map(move |line| format!("{{enchant}}{{variant:{id}}}{line}"))
        })
        .collect();
    names
        .map(|name| format!("Variant: {name}"))
        .chain([
            format!("Selected Variant: {ANY_ID}"),
            format!("Implicits: {}", enchants.len()),
        ])
        .chain(enchants)
        .collect()
}

/// The chosen enchantment of `item`, a card of the base `base_name`. `None` for any enchantment.
pub(super) fn chosen<'a>(
    game_data: &'a GameData,
    base_name: &str,
    item: &ItemText,
) -> Option<&'a ClusterJewelSkillDef> {
    let id = item.variants.first()?.selected?;
    let index = usize::try_from(id.checked_sub(ANY_ID + 1)?).ok()?;
    skills(game_data, base_name).get(index).copied()
}

impl ItemText {
    /// A search that only the chosen enchantment of a cluster jewel matches, so that a link opens
    /// another entry of the jewel at it. Empty for any enchantment, and `None` for other items.
    #[must_use]
    pub fn enchantment_search(&self) -> Option<String> {
        let selector = self.variants.first().filter(|_| !self.is_unique)?;
        let tag = format!("{{variant:{}}}", selector.selected?);
        let mut lines = self.raw.lines();
        let line = lines.find_map(|line| Some(line.split_once(&tag)?.1));
        Some(line.map_or_default(|line| format!("\"{line}\"")))
    }
}
