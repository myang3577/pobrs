//! The sources and the modifier entries of upstream "Add Modifier to Item"
//! (`ItemsTabClass:AddCustomModifierToDisplayItem`).

use pob_build::{AffixGroupOption, AffixQuery, AffixSource, AffixTierOption, AffixType};
use pob_core::Game;

use super::affixes::{affix_type_label, is_base_pool};

/// A source of the dialog: a crafting source, the prefix or suffix pool, or a custom line.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ModifierSourceId {
    /// A crafting source.
    Craft(AffixSource),
    /// The prefixes of the affix pools of the item.
    Prefix,
    /// The suffixes of the affix pools of the item.
    Suffix,
    /// The text of a custom modifier.
    Custom,
}

/// A source of the Source drop-down.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ModifierSource {
    /// The source.
    pub id: ModifierSourceId,
    /// The label of the entry.
    pub label: &'static str,
}

/// A modifier of the Modifier drop-down: one tier of an affix group.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModifierEntry {
    /// The group of the tier.
    pub group: AffixGroupOption,
    /// The tier.
    pub tier: AffixTierOption,
    /// The label of the entry.
    pub label: String,
}

/// The crafting sources of `game`, in upstream order, with upstream labels.
const fn craft_sources(game: Game) -> &'static [(AffixSource, &'static str)] {
    match game {
        Game::Poe1 => &[
            (AffixSource::Master, "Crafting Bench"),
            (AffixSource::Essence, "Essence"),
            (AffixSource::Veiled, "Veiled"),
            (AffixSource::Beastcraft, "Beastcraft"),
            (AffixSource::Necropolis, "Necropolis"),
            (AffixSource::Fossil, "Fossil"),
            (AffixSource::Delve, "Delve Drop-restricted"),
            (AffixSource::Incursion, "Incursion Drop-restricted"),
        ],
        Game::Poe2 => &[
            (AffixSource::Essence, "Essence"),
            (AffixSource::Desecrated, "Desecrated"),
            (AffixSource::RuneInfluenced, "Rune-Influenced"),
            (AffixSource::Bloodmarked, "Bloodmarked"),
            (AffixSource::Emotion, "Emotion"),
        ],
    }
}

const AFFIX_POOLS: [ModifierSource; 2] = [
    ModifierSource {
        id: ModifierSourceId::Prefix,
        label: "Prefix",
    },
    ModifierSource {
        id: ModifierSourceId::Suffix,
        label: "Suffix",
    },
];

const CUSTOM: ModifierSource = ModifierSource {
    id: ModifierSourceId::Custom,
    label: "Custom",
};

/// The sources of an item that has modifiers of `available`, in upstream order. A crafted item
/// gets its prefixes and suffixes from its affix drop-downs, so it has no Prefix or Suffix source.
#[must_use]
pub fn modifier_sources(
    game: Game,
    available: &[AffixSource],
    crafted: bool,
) -> Vec<ModifierSource> {
    let crafts = craft_sources(game)
        .iter()
        .filter(|(source, _)| available.contains(source))
        .map(|&(source, label)| ModifierSource {
            id: ModifierSourceId::Craft(source),
            label,
        });
    let pools: &[ModifierSource] =
        if !crafted && available.iter().any(|source| is_base_pool(*source)) {
            &AFFIX_POOLS
        } else {
            &[]
        };
    match game {
        Game::Poe1 => crafts
            .chain(pools.iter().copied())
            .chain([CUSTOM])
            .collect(),
        Game::Poe2 => pools
            .iter()
            .copied()
            .chain(crafts)
            .chain([CUSTOM])
            .collect(),
    }
}

/// The affix pool query of a source. The whole pool lists the sources of the item.
#[must_use]
pub fn source_query(source: Option<ModifierSourceId>) -> AffixQuery {
    match source {
        None | Some(ModifierSourceId::Custom) => AffixQuery::default(),
        Some(ModifierSourceId::Prefix) => AffixQuery {
            affix_type: Some(AffixType::Prefix),
            ..AffixQuery::default()
        },
        Some(ModifierSourceId::Suffix) => AffixQuery {
            affix_type: Some(AffixType::Suffix),
            ..AffixQuery::default()
        },
        Some(ModifierSourceId::Craft(source)) => AffixQuery {
            source: Some(source),
            ..AffixQuery::default()
        },
    }
}

/// The upstream label of a modifier of `source`.
fn entry_label(
    source: ModifierSourceId,
    group: &AffixGroupOption,
    tier: &AffixTierOption,
) -> String {
    let lines = tier.lines.join("/");
    let affix_type = affix_type_label(group.affix_type);
    match source {
        ModifierSourceId::Prefix
        | ModifierSourceId::Suffix
        | ModifierSourceId::Craft(AffixSource::Bloodmarked) => {
            format!("{}   [{lines}]", tier.affix_name)
        }
        ModifierSourceId::Craft(AffixSource::Essence) => {
            format!("{}   [{lines}] ({affix_type})", tier.affix_name)
        }
        _ => format!("{lines} ({affix_type})"),
    }
}

/// Whether `group` is a modifier of `source`.
fn of_source(source: ModifierSourceId, group: &AffixGroupOption) -> bool {
    match source {
        ModifierSourceId::Prefix => {
            group.affix_type == AffixType::Prefix && is_base_pool(group.source)
        }
        ModifierSourceId::Suffix => {
            group.affix_type == AffixType::Suffix && is_base_pool(group.source)
        }
        ModifierSourceId::Craft(craft) => group.source == craft,
        ModifierSourceId::Custom => false,
    }
}

/// The modifiers of `source` in `groups`, one for each tier.
#[must_use]
pub fn modifier_entries(
    source: ModifierSourceId,
    groups: &[AffixGroupOption],
) -> Vec<ModifierEntry> {
    groups
        .iter()
        .filter(|group| of_source(source, group))
        .flat_map(|group| {
            group.tiers.iter().map(|tier| ModifierEntry {
                group: group.clone(),
                tier: tier.clone(),
                label: entry_label(source, group, tier),
            })
        })
        .collect()
}

/// The tag of the lines that a modifier adds: bench crafts are crafted, Desecrated and
/// Bloodmarked modifiers keep the tag of their source, and the others are custom.
#[must_use]
pub fn entry_tag(group: &AffixGroupOption) -> Option<String> {
    match group.source {
        AffixSource::Master | AffixSource::Desecrated | AffixSource::Bloodmarked => None,
        _ => Some("custom".to_owned()),
    }
}
