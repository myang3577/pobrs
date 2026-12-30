//! Parses raw item text into the sections of an in-game item card, and puts the values that the
//! calculation computes into them.

pub mod art;
#[cfg(test)]
mod art_tests;
#[cfg(test)]
mod build_tests;
mod catalyst;
mod database;
mod header;
mod keys;
mod lines;
#[cfg(test)]
mod tests;
mod variant_search;
#[cfg(test)]
mod variant_tests;
mod variants;

use pob_core::item::card::{CardLineKind, CardNode, CardSection, ItemCard};
use pob_core::item::card_note::{CardNote, NoteLine};
use pob_core::item::consumable::EffectiveStats;
use pob_core::item::requirements::{RequirementPart, StatState, class_state};
use pob_core::item::usage::CardUsageLine;
use pob_core::tree_annotations::NodeGrantedSkill;

pub use self::art::{
    HeaderArtKeys, build_item_icon, flanking_badges, item_header_art_keys, item_type_icon,
    poe2_item_type_icon,
};
pub use self::catalyst::DisplayCatalyst;
pub use self::database::{CardColor, CardSpan, CardText};
use self::header::Header;
use self::lines::Draft;
pub use self::variant_search::matching_variant;

/// Rarity of an item, which colors its name and its card.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ItemRarity {
    /// Normal item.
    Normal,
    /// Magic item.
    Magic,
    /// Rare item.
    Rare,
    /// Unique item, also Foil and Relic items.
    Unique,
}

/// Rarity tier of the header art: Foil and Gem have their own art.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ItemArtRarity {
    /// Normal item.
    Normal,
    /// Magic item.
    Magic,
    /// Rare item.
    Rare,
    /// Unique item.
    Unique,
    /// Foil (Relic) unique item.
    Foil,
    /// Gem.
    Gem,
}

impl ItemArtRarity {
    /// The rarity of the item text: Foil is Unique and Gem is Normal.
    #[must_use]
    pub const fn rarity(self) -> ItemRarity {
        match self {
            Self::Normal | Self::Gem => ItemRarity::Normal,
            Self::Magic => ItemRarity::Magic,
            Self::Rare => ItemRarity::Rare,
            Self::Unique | Self::Foil => ItemRarity::Unique,
        }
    }
}

/// A modifier line of an item card.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DisplayMod {
    /// Kind of the modifier, which sets its color.
    pub kind: CardLineKind,
    /// Text of the line.
    pub text: String,
    /// Whether the calculation reads the whole line.
    pub supported: bool,
    /// Whether the user turned the line off.
    pub disabled: bool,
    /// Index of the line in the item text. `None` when the text does not hold the line.
    pub source: Option<usize>,
    /// The lines below the line, such as the bonuses of an affinity. Only the calculation gives
    /// them.
    pub notes: Vec<NoteLine>,
}

/// A `Label: value` property of an item card.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DisplayProperty {
    /// Name of the property.
    pub label: String,
    /// Value with its unit.
    pub value: String,
    /// Whether the modifiers or the quality of the item change the value of its base.
    pub modified: bool,
}

/// The base of an item as the backend resolves it, with the base lines of its variants.
#[derive(Debug, Clone, Copy)]
pub struct ResolvedBase<'a> {
    /// Base of the selected variant.
    pub base_name: &'a str,
    /// Lines of the text that give the base of each variant.
    pub base_lines: &'a [String],
}

/// The sections of an item card, in display order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ItemDisplay {
    /// Rarity of the item.
    pub rarity: ItemRarity,
    /// Rarity tier of the header art.
    pub art_rarity: ItemArtRarity,
    /// Whether the base has `PoE` 2 `Runeforged` or `Runemastered` naming.
    pub is_runic: bool,
    /// Influence and special markers in order, for the header badges.
    pub badge_markers: Vec<String>,
    /// Name line.
    pub name: String,
    /// Base type line. Magic and Normal items have one name line only.
    pub base_type: Option<String>,
    /// Item type line, for example `Ezomyte Body Armour` (`PoE` 2) or `Rune Dagger` (`PoE` 1
    /// weapons). Only the calculation gives it.
    pub type_line: Option<String>,
    /// Influences, for example `Shaper`.
    pub influences: Vec<String>,
    /// Catalyst and its quality.
    pub catalyst: Option<DisplayCatalyst>,
    /// Socketed runes.
    pub runes: Vec<String>,
    /// Properties, for example `Quality: +20%`.
    pub properties: Vec<DisplayProperty>,
    /// What a flask, charm, or tincture does when it is used. Only the calculation computes it.
    pub usage: Vec<CardUsageLine>,
    /// The lines that the card of a database item adds: variant, league, source, and upgrades.
    pub database: Vec<CardText>,
    /// Requirements, for example `Level 60`.
    pub requirements: Vec<RequirementPart>,
    /// The class of a `Requires Class` line, and whether the build has it.
    pub class_restriction: Option<(String, StatState)>,
    /// Enchantments.
    pub enchants: Vec<DisplayMod>,
    /// Implicit modifiers.
    pub implicits: Vec<DisplayMod>,
    /// Explicit, crafted, and fractured modifiers.
    pub explicits: Vec<DisplayMod>,
    /// The notables or the keystone of a cluster jewel.
    pub cluster_nodes: Vec<CardNode>,
    /// Flags such as `Corrupted`.
    pub flags: Vec<String>,
    /// Lines of the flavour text. Only the calculation gives it.
    pub flavour: Vec<String>,
    /// What the build makes of a flask, charm, or tincture.
    pub effective: Option<EffectiveStats>,
    /// The skills that the item grants.
    pub granted_skills: Vec<NodeGrantedSkill>,
}

/// A requirement of item text, such as `Level 60` or `120 Str`.
fn requirement_part(text: &str) -> RequirementPart {
    if let Some(level) = text.strip_prefix("Level ") {
        return RequirementPart {
            label: "Level".to_owned(),
            value: level.trim().to_owned(),
            label_first: true,
            state: StatState::Plain,
        };
    }
    match text.split_once(' ') {
        Some((value, label)) if value.chars().all(|ch| ch.is_ascii_digit() || ch == ',') => {
            RequirementPart {
                label: label.to_owned(),
                value: value.to_owned(),
                label_first: false,
                state: StatState::Plain,
            }
        }
        _ => RequirementPart::plain(text),
    }
}

/// Item text properties that the calculation computes.
const COMPUTED_LABELS: &[&str] = &[
    "Armour",
    "Attacks per Second",
    "Block",
    "Chance to Block",
    "Chaos Damage",
    "Critical Strike Chance",
    "Elemental Damage",
    "Energy Shield",
    "Evasion",
    "Evasion Rating",
    "Physical Damage",
    "Spirit",
    "Ward",
    "Weapon Range",
];

fn contains_word(text: &str, word: &str) -> bool {
    text.split(|ch: char| !ch.is_alphanumeric() && ch != '_')
        .any(|part| part == word)
}

impl ItemDisplay {
    /// Parses raw item text. Both the `PoB` item text and the game copy style work: a separator
    /// line starts a new block, and a modifier can end with a `(crafted)` style marker or start
    /// with `{crafted}` style tags. `base` is the base of the item when the backend knows it.
    #[must_use]
    pub fn parse(raw: &str, base: Option<ResolvedBase<'_>>) -> Self {
        let header = Header::parse(raw).with_variant_base(base);
        let draft = Draft::parse(&header);
        let mods = draft.shown_mods();
        let database = draft.database_lines();
        let mut badge_markers: Vec<String> = draft
            .influences
            .iter()
            .chain(&draft.special_badges)
            .cloned()
            .collect();
        if mods.iter().any(|m| m.kind == CardLineKind::Fractured)
            && !badge_markers.iter().any(|m| m == "Fractured")
        {
            badge_markers.push("Fractured".to_owned());
        }
        let of_kind = |pick: fn(CardLineKind) -> bool| -> Vec<DisplayMod> {
            mods.iter().filter(|m| pick(m.kind)).cloned().collect()
        };
        let is_runic = {
            let named = header.base_type.as_deref().unwrap_or(&header.name);
            contains_word(named, "Runeforged") || contains_word(named, "Runemastered")
        };
        Self {
            rarity: header.art_rarity.rarity(),
            art_rarity: if draft.is_foil {
                ItemArtRarity::Foil
            } else {
                header.art_rarity
            },
            is_runic,
            badge_markers,
            catalyst: draft.catalyst(),
            enchants: of_kind(|kind| kind == CardLineKind::Enchant),
            implicits: of_kind(|kind| kind == CardLineKind::Implicit),
            explicits: of_kind(|kind| {
                !matches!(kind, CardLineKind::Enchant | CardLineKind::Implicit)
            }),
            name: header.name,
            base_type: header.base_type,
            type_line: None,
            influences: draft.influences,
            runes: draft.runes,
            properties: draft.properties,
            usage: Vec::new(),
            database,
            requirements: draft
                .requirements
                .iter()
                .map(|text| requirement_part(text))
                .collect(),
            class_restriction: draft
                .class_restriction
                .map(|class| (class, StatState::Plain)),
            cluster_nodes: Vec::new(),
            flags: draft.flags,
            flavour: Vec::new(),
            effective: None,
            granted_skills: Vec::new(),
        }
    }

    /// The card with the values that the calculation computes in `card`. `ranges` shows the
    /// ranges of the modifier values in place of the rolled values.
    #[must_use]
    pub fn with_card(self, card: Option<&ItemCard>, ranges: bool) -> Self {
        let Some(card) = card else {
            return self;
        };
        let section = |section: CardSection| -> Vec<DisplayMod> {
            card.lines
                .iter()
                .filter(|line| line.section == section)
                .map(|line| DisplayMod {
                    kind: line.kind,
                    text: if ranges {
                        line.range_text.clone()
                    } else {
                        line.text.clone()
                    },
                    supported: line.supported,
                    disabled: line.disabled,
                    source: line.source,
                    notes: line.note.as_ref().map_or_else(Vec::new, CardNote::lines),
                })
                .collect()
        };
        let properties = if card.properties.is_empty() {
            self.properties
        } else {
            let (quality, own): (Vec<_>, Vec<_>) = self
                .properties
                .into_iter()
                .filter(|p| !COMPUTED_LABELS.contains(&p.label.as_str()))
                .partition(|p| p.label == "Quality");
            let computed = card.properties.iter().map(|p| DisplayProperty {
                label: p.label.clone(),
                value: p.value.clone(),
                modified: p.modified,
            });
            quality.into_iter().chain(computed).chain(own).collect()
        };
        let mut badge_markers = self.badge_markers;
        for marker in &card.badge_markers {
            if !badge_markers.contains(marker) {
                badge_markers.push(marker.clone());
            }
        }
        let catalyst = self.catalyst.map(|shown| match &card.catalyst {
            Some(name) => DisplayCatalyst {
                name: name.clone(),
                ..shown
            },
            None => shown,
        });
        Self {
            badge_markers,
            catalyst,
            type_line: card.type_line.clone(),
            enchants: section(CardSection::Enchant),
            implicits: section(CardSection::Implicit),
            explicits: section(CardSection::Explicit),
            properties,
            requirements: card.requirements.parts(card.build.as_ref()),
            class_restriction: card
                .class_restriction
                .as_ref()
                .map(|class| (class.clone(), class_state(class, card.build.as_ref()))),
            cluster_nodes: card.cluster_nodes.clone(),
            usage: card.usage.clone(),
            effective: card.effective.clone(),
            granted_skills: card.granted_skills.clone(),
            flavour: card.flavour.clone(),
            ..self
        }
    }
}

/// The rarity of raw item text. Text without a rarity line is Normal.
#[must_use]
pub fn item_rarity(raw: &str) -> ItemRarity {
    Header::parse(raw).art_rarity.rarity()
}

/// Modifier text of all variants, for searches in the item catalog.
#[must_use]
pub fn item_modifier_text(raw: &str) -> String {
    Draft::parse(&Header::parse(raw))
        .mods
        .iter()
        .map(|m| m.display.text.as_str())
        .collect::<Vec<_>>()
        .join("\n")
}
