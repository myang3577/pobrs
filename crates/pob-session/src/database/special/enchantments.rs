//! The enchantments (`PoE` 1) of a type of item, by source, and those of a helmet, by skill.

use pob_build::{EnchantmentSkillGroup, GameData, base_enchantments};
use pob_data_gen::game_data::BaseItemDef;

use super::{ModifierList, ModifierRow, ModifierTier, counted};
use crate::database::{DetailSection, SectionBody};

/// The start of the name of a skill that the game client never shows.
const UNUSED: &str = "[DNT]";

/// The lines of the enchantment `text`.
fn lines(text: &str) -> impl Iterator<Item = &str> {
    text.split('/')
}

/// The enchantments of a skill, the best labyrinth first.
fn skill_row(group: EnchantmentSkillGroup) -> ModifierRow {
    let count = group.sources.iter().map(|source| source.lines.len()).max();
    let tiers = group.sources.into_iter().map(|source| ModifierTier {
        name: source.label,
        lines: source.lines,
    });
    ModifierRow {
        label: group.skill,
        is_skill: true,
        detail: counted(count.unwrap_or_default(), "enchantment"),
        tiers: tiers.collect(),
    }
}

/// The enchantments of the items of `base`. New helmets cannot get theirs.
pub(super) fn section(game_data: &GameData, base: &BaseItemDef) -> Option<DetailSection> {
    let catalog = base_enchantments(game_data, base);
    let is_legacy = !catalog.skills.is_empty();
    let lists: Vec<ModifierList> = if is_legacy {
        let skills = catalog.skills.into_iter();
        let skills = skills.filter(|group| !group.skill.starts_with(UNUSED));
        vec![ModifierList {
            title: None,
            rows: skills.map(skill_row).collect(),
        }]
    } else {
        let sources = catalog.sources.into_iter();
        let row = |text: &String| ModifierRow::plain(lines(text).collect::<Vec<_>>().join(" / "));
        sources
            .map(|source| ModifierList {
                title: Some(source.label),
                rows: source.lines.iter().map(row).collect(),
            })
            .collect()
    };
    let title = if is_legacy {
        "Enchantments (legacy)"
    } else {
        "Enchantments"
    };
    (!lists.is_empty()).then(|| DetailSection {
        title: title.to_owned(),
        body: SectionBody::Modifiers {
            note: None,
            is_legacy,
            lists,
        },
    })
}
