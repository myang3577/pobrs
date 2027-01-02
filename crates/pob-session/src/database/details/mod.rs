//! The details of an entry: its card, as the game shows it, and the sections below the card.

pub(super) mod added_passives;
mod cards;
pub(super) mod enchantments;
pub(super) mod foulborn;
mod gem_levels;
mod gems;
mod items;
mod minions;
pub(super) mod modifiers;
mod quality;
mod reference;
mod skills;
mod variants;

use std::collections::BTreeMap;

use pob_build::{AffixGroupOption, GameData, GemTooltip};
use pob_core::item::card::ItemCard;
use pob_core::keywords::Keyword;
use pob_data_gen::game_data::FoulbornModDef;
use pob_data_gen::reference::ReferenceCategory;

pub use self::gem_levels::{ColumnGroup, LevelTable};
pub use self::gems::GemPreview;
pub use self::minions::MinionStats;
pub use self::modifiers::has_known_weights;
pub use self::quality::AdditionalQuality;
pub use self::variants::VariantChoice;
use super::mechanics::affinities;
use super::special::{ModifierList, synthesis};
use super::{ConqueredPassive, DatabaseCategory, EntryId, atlas};
use crate::views::items::crafting::controls::VariantSelector;
use crate::views::tree::nodes::TreeNodeView;
use crate::{BuildSession, SessionError};

/// The details of an entry.
#[derive(Debug, Clone, PartialEq)]
pub struct EntryDetails {
    /// The card.
    pub card: EntryCard,
    /// The sections below the card.
    pub sections: Vec<DetailSection>,
}

/// The card of an entry.
#[derive(Debug, Clone, PartialEq)]
pub enum EntryCard {
    /// A gem.
    Gem(Box<GemCard>),
    /// A unique item or a base item.
    Item(Box<ItemText>),
    /// A passive.
    Passive(Box<PassiveCard>),
    /// A passive of the Atlas tree.
    AtlasPassive(Box<TreeNodeView>),
    /// A keyword.
    Keyword(Box<Keyword>),
    /// A tattoo and the skills that it triggers.
    Tattoo {
        /// The stats and placement rules.
        blocks: Vec<TextBlock>,
        /// The skills at their trigger levels.
        skills: Vec<(String, GemTooltip)>,
    },
    /// Another thing, as text.
    Text(Vec<TextBlock>),
}

/// The card of a gem.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GemCard {
    /// The name.
    pub name: String,
    /// The gem ID.
    pub gem_id: String,
    /// The ID of the skill that the gem grants.
    pub skill_id: String,
    /// The level that the card shows first: the highest level without bonuses.
    pub level: u32,
    /// The highest level that the gem has values for.
    pub max_level: u32,
    /// The gem at `level` without quality.
    pub preview: GemPreview,
}

/// The card of a passive.
#[derive(Debug, Clone, PartialEq)]
pub struct PassiveCard {
    /// The passive.
    pub node: TreeNodeView,
    /// The tooltip of each skill that the passive grants, by the ID of the skill.
    pub skills: Vec<(String, GemTooltip)>,
}

/// The card of an item.
#[derive(Debug, Clone, PartialEq)]
pub struct ItemText {
    /// The item text.
    pub raw: String,
    /// The selectors of the variant and of the version, or of the enchantment of a cluster jewel,
    /// with the shown one.
    pub variants: Vec<VariantSelector>,
    /// The base item ID, when the game data has the base.
    pub base_id: Option<String>,
    /// The name of the base of the shown variant.
    pub base_name: String,
    /// The lines of the text that give the base of each variant.
    pub base_lines: Vec<String>,
    /// The values that the calculation gives the card.
    pub card: Option<ItemCard>,
    /// The tooltip of each skill that the item grants, by the ID of the skill.
    pub skills: Vec<(String, GemTooltip)>,
    /// Whether the item is unique.
    pub is_unique: bool,
}

/// Lines of a text card, under a heading when they have one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TextBlock {
    /// The heading.
    pub heading: Option<String>,
    /// The lines.
    pub lines: Vec<String>,
}

/// A section of the details.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DetailSection {
    /// The title.
    pub title: String,
    /// The content.
    pub body: SectionBody,
}

/// The content of a section.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SectionBody {
    /// Lines of text. A multiline group starts with its heading.
    Lines(Vec<String>),
    /// A table of values.
    Table(Table),
    /// The level-by-level numbers of the skills of a gem.
    GemLevels(Vec<LevelTable>),
    /// Other entries.
    Links(Vec<EntryLink>),
    /// What quality does for a gem.
    Quality {
        /// The effects that each gem has.
        normal: Vec<TextBlock>,
        /// The effects that need a passive.
        additional: Option<AdditionalQuality>,
    },
    /// The effect of each entry of a list, in groups.
    Effects {
        /// What the player needs to know to read the effects.
        note: Option<String>,
        /// The groups.
        groups: Vec<EffectGroup>,
    },
    /// The modifiers of a unique item that have a Foulborn form.
    Foulborn(Vec<FoulbornModDef>),
    /// What the passives that a Timeless Jewel conquers become or get.
    Conquered(Vec<ConqueredPassive>),
    /// Affixes, each with its tiers.
    Affixes {
        /// The prefixes and the suffixes, and the modifiers that are neither.
        lists: Vec<AffixList>,
        /// Whether the weights of the tiers are known. A tier with the weight 1 has no known one.
        has_weights: bool,
        /// The lowest and the highest weight of each tier whose weight depends on the skill of the
        /// cluster jewel, by the ID of the tier. The lowest is 0 when a skill excludes the tier.
        weight_ranges: BTreeMap<String, (u32, u32)>,
        /// The part of the random pool that the affixes are, when their odds are known.
        pool: Option<PoolPart>,
        /// What the player needs to know about estimated weights.
        note: Option<String>,
        /// The passive that an affix adds to the tree, by the ID of its first tier.
        passives: BTreeMap<String, EntryEffect>,
    },
    /// Modifiers that are not in the affix pools, such as enchantments.
    Modifiers {
        /// What the player needs to know to read the modifiers.
        note: Option<String>,
        /// Whether new items cannot get the modifiers.
        is_legacy: bool,
        /// The modifiers of each origin.
        lists: Vec<ModifierList>,
    },
}

/// A part of the affixes that a random modifier comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PoolPart {
    /// Every item has them in its pool.
    Normal,
    /// Only an item with the influence has them in its pool.
    Influence,
}

/// Entries of the same kind with their effects.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EffectGroup {
    /// The kind. An empty title puts the rows directly under the section title.
    pub title: String,
    /// The entries.
    pub rows: Vec<EntryEffect>,
}

/// What an entry does for the item or the passive that lists it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EntryEffect {
    /// The entry.
    pub entry: EntryLink,
    /// The effects.
    pub effects: Vec<TextBlock>,
}

/// The affixes of one kind.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AffixList {
    /// `Prefixes` or `Suffixes`. `None` for modifiers that are neither, such as implicits.
    pub title: Option<&'static str>,
    /// The affixes. A section with only prefixes has an empty list of suffixes.
    pub groups: Vec<AffixGroupOption>,
}

/// A table of values.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Table {
    /// The name of each column.
    pub columns: Vec<String>,
    /// The cells of each row, in the order of the columns.
    pub rows: Vec<Vec<String>>,
}

/// A link to another entry.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EntryLink {
    /// The entry.
    pub id: EntryId,
    /// The name of the entry.
    pub name: String,
}

impl DetailSection {
    /// The section `title` with links to the entries of `category`. `None` without a link.
    pub(super) fn links(
        title: &str,
        category: DatabaseCategory,
        entries: impl IntoIterator<Item = (String, String)>,
    ) -> Option<Self> {
        let links: Vec<EntryLink> = entries
            .into_iter()
            .map(|(key, name)| EntryLink {
                id: EntryId { category, key },
                name,
            })
            .collect();
        (!links.is_empty()).then(|| Self {
            title: title.to_owned(),
            body: SectionBody::Links(links),
        })
    }

    /// The section `title` with `lines`. `None` without a line.
    pub(super) fn lines(title: &str, lines: Vec<String>) -> Option<Self> {
        (!lines.is_empty()).then(|| Self {
            title: title.to_owned(),
            body: SectionBody::Lines(lines),
        })
    }
}

/// The details of the entry `id`, an item with variants at the one of `choice`. `None` when
/// `game_data` does not have it.
pub(super) fn details(
    session: &BuildSession,
    game_data: &GameData,
    id: &EntryId,
    choice: &VariantChoice,
) -> Result<Option<EntryDetails>, SessionError> {
    let key = id.key.as_str();
    Ok(match id.category {
        DatabaseCategory::Reference(category) => {
            reference::reference(&*session.reference_data(game_data.game)?, category, key)
        }
        DatabaseCategory::Gems => gems::gem(game_data, key)?,
        DatabaseCategory::Uniques => items::unique(session, game_data, key, choice)?,
        DatabaseCategory::Bases => items::base(session, game_data, key, choice)?,
        DatabaseCategory::Modifiers => {
            let listed = affinities::details(session, game_data, key)?;
            match listed.or_else(|| synthesis::details(game_data, key)) {
                None => modifiers::pool(session, game_data, key, choice)?,
                listed => listed,
            }
        }
        DatabaseCategory::Passives => cards::passive(game_data, key)?,
        DatabaseCategory::Atlas => atlas::details(game_data, key)?,
        DatabaseCategory::Keywords => cards::keyword(game_data, key),
        DatabaseCategory::Runes => cards::rune(session, game_data, key)?,
        DatabaseCategory::Tattoos => cards::tattoo(game_data, key)?,
        DatabaseCategory::Pantheon => cards::god(game_data, key),
        DatabaseCategory::Monsters => {
            let data = session.reference_data(game_data.game)?;
            let Some((name, mut spectre)) = cards::monster(session, game_data, key)? else {
                return Ok(reference::reference(
                    &data,
                    ReferenceCategory::Monsters,
                    key,
                ));
            };
            spectre.sections.extend(reference::boss(&data, &name));
            Some(spectre)
        }
    })
}
